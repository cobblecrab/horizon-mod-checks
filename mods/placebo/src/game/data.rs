// The data packs' files for the registries: `crate::game::world_entry::fnr_placebo`. The game's own reader only knows the kinds of
// files Minecraft has.
use ::horizon_client::crafting::{Ingredient, recipe_result};
use ::horizon_client::items::Items;
use ::horizon_client_core::potions;
use ::horizon_client_core::registries::Registries;
use ::horizon_client_core::scoreboard::json_to_tag;
use ::horizon_command::item::decode_component;
use ::mod_placebo::registry::{self, Facts, Files};
use ::serde_json::{Value, json};
use ::std::cell::OnceCell;

use crate::game::functions::PackStack;
use crate::game::{Game, functions, load_conditions};

struct World<'a> {
    game: &'a Game<'a>,
    root: &'a ::std::path::Path,
    stack: &'a PackStack,
    conditions: ::horizon_world::conditions::LoadConditions,
    /// All files of the data packs and of the mods, read when they're asked for. What a mod only adds while the game runs isn't there yet.
    files: OnceCell<(Vec<(String, Vec<Vec<u8>>)>, Vec<::horizon_world::pack_filter::PackFilter>)>,
    /// The items as they will be in this world, with the data packs' tags and enchantments. The game makes them a moment later. They are
    /// only made here too when a file asks for something that needs them.
    items: OnceCell<Option<(Items, Registries)>>,
}

/// The lists that data packs can add to and that a part of an item can name something of.
const LISTS: [&str; 14] = [
    "banner_pattern",
    "cat_sound_variant",
    "cat_variant",
    "chicken_variant",
    "cow_variant",
    "frog_variant",
    "instrument",
    "jukebox_song",
    "painting_variant",
    "pig_variant",
    "trim_material",
    "trim_pattern",
    "wolf_sound_variant",
    "wolf_variant",
];

/// What the game doesn't look at even in a command: the part, where in it, and of which list it names something.
const NAMES: [(&str, &str, &str); 18] = [
    ("banner_patterns", "*/pattern", "banner_pattern"),
    ("blocks_attacks", "block_sound", "sound_event"),
    ("blocks_attacks", "bypassed_by", "damage_type"),
    ("blocks_attacks", "disabled_sound", "sound_event"),
    ("break_sound", "", "sound_event"),
    ("can_break", "*/blocks", "block"),
    ("can_break", "blocks", "block"),
    ("can_place_on", "*/blocks", "block"),
    ("can_place_on", "blocks", "block"),
    ("consumable", "sound", "sound_event"),
    ("cow/variant", "", "cow_variant"),
    ("damage_type", "", "damage_type"),
    ("equippable", "equip_sound", "sound_event"),
    ("frog/variant", "", "frog_variant"),
    ("painting/variant", "", "painting_variant"),
    ("pig/variant", "", "pig_variant"),
    ("provides_banner_patterns", "", "banner_pattern"),
    ("provides_trim_material", "", "trim_material"),
];

/// What lies there. A `*` is every one of a list.
fn at<'v>(value: &'v Value, path: &str) -> Vec<&'v Value> {
    let (step, rest) = path.split_once('/').unwrap_or((path, ""));
    match step {
        "" => vec![value],
        "*" => value.as_array().into_iter().flatten().flat_map(|one| at(one, rest)).collect(),
        _ => value.get(step).map_or_else(Vec::new, |one| at(one, rest)),
    }
}

/// `StringUtil.isValidPlayerName`.
fn player_name(name: &str) -> bool {
    name.len() <= 16 && name.bytes().all(|letter| (33..127).contains(&letter))
}

impl World<'_> {
    fn overlay(&self) -> ::horizon_world::loot::PackOverlay<'_> {
        let (files, hidden) =
            self.files.get_or_init(|| (functions::overlay_files(self.stack, Vec::new()), functions::pack_filters(self.stack)));
        ::horizon_world::loot::PackOverlay { conditions: &self.conditions, files, hidden }
    }

    fn own(&self) -> Option<&(Items, Registries)> {
        let make = || {
            let res = &self.game.res;
            let items = Items::load_with_enchantments(self.root, self.game.pack.assets.registry, res.facts(), &self.overlay(), res.item_defaults(), None);
            let mut items = items.inspect_err(|error| ::log::error!("[placebo] The items of the data packs can't be read: {error}")).ok()?;
            super::class_tags::install(&mut items, res.facts());
            if let Ok(damage) = ::horizon_world::damage_source::Catalog::load(self.root, &self.overlay()) {
                items.bind_component_damage_catalog(&damage);
            }
            let lists = self.lists(&items);
            Some((items, lists))
        };
        self.items.get_or_init(make).as_ref()
    }

    fn items(&self) -> &Items {
        self.own().map_or_else(|| self.game.items(), |(items, _)| items)
    }

    /// The items come with Minecraft's own lists. Here what mods and data packs add to them is there too.
    fn lists(&self, items: &Items) -> Registries {
        let mut lists = (*items.component_registry).clone();
        let mut add = |list: &str, ids: Vec<String>, tags: Vec<String>| {
            // An empty list is one that the game doesn't know, and then every name in it is right.
            if let Some(entry) = lists.by_registry.get_mut(&format!("minecraft:{list}")).filter(|entry| !entry.ids.is_empty()) {
                entry.ids.extend(ids);
                entry.tags.extend(tags);
            }
        };
        for list in LISTS {
            let overlay = self.overlay();
            let ids = overlay.kind(list).map(|(id, _)| id.to_owned()).collect();
            add(list, ids, overlay.tag_kind(list).map(|(id, _)| id).collect());
        }
        let keys = |tags: &::std::collections::HashMap<String, Vec<String>>| tags.keys().cloned().collect();
        let known = &self.game.ui.registries;
        add("item", items.order.iter().map(ToString::to_string).collect(), keys(&items.item_tag_order));
        add("block", known.blocks.keys().cloned().collect(), keys(&items.block_tag_order));
        add("attribute", self.game.motion.attributes.attributes().map(|(_, one)| one.name.clone()).collect(), Vec::new());
        add("potion", self.potions(), Vec::new());
        let effects = ::horizon_client::brewing::all_effects();
        add("mob_effect", effects.map(|one| ::horizon_client::brewing::namespaced(one.id).to_string()).collect(), Vec::new());
        lists
    }

    /// Whether this names something that's there, by its name, by a tag or in a list. Whole things may be written out instead.
    fn named(&self, lists: &Registries, list: &str, value: &Value) -> bool {
        let list = format!("minecraft:{list}");
        let known = lists.ids(&list);
        let there = |name: &str| match name.strip_prefix('#') {
            Some(tag) => lists.tags(&list).contains(&registry::full(tag)),
            None => {
                let name = registry::full(name);
                // Of the sounds of other mods the game has no list.
                known.contains(&name) || (list == "minecraft:sound_event" && self.of_a_mod(&name))
            }
        };
        known.is_empty()
            || match value {
                Value::String(name) => there(name),
                Value::Array(names) => names.iter().filter_map(Value::as_str).all(there),
                _ => true,
            }
    }

    fn of_a_mod(&self, name: &str) -> bool {
        let owner = name.split(':').next().unwrap_or_default();
        owner != "minecraft" && self.conditions.allows_file(&json!({"neoforge:conditions": [{"type": "neoforge:mod_loaded", "modid": owner}]}), name)
    }

    /// Whether the game would take this part of an item in a command.
    fn part(&self, lists: &Registries, id: &str, value: &Value) -> bool {
        let id = registry::full(id);
        let known = match (id.as_str(), value) {
            ("minecraft:profile", profile) => profile.as_str().or_else(|| profile.get("name")?.as_str()).is_none_or(player_name),
            // The kinds of villagers that mods add are in no list either.
            ("minecraft:villager/variant", Value::String(name)) if self.of_a_mod(&registry::full(name)) => true,
            _ => decode_component(&id, &json_to_tag(value), lists).is_ok(),
        };
        let short = id.strip_prefix("minecraft:").unwrap_or_default();
        known && NAMES.iter().filter(|(part, ..)| *part == short).all(|(_, path, list)| at(value, path).into_iter().all(|one| self.named(lists, list, one)))
    }
}

/// Whether a list of items in this ingredient, or in one that it's made of, names a tag. The parts of NeoForge's `compound` and
/// `intersection` are ingredients themselves, so there a tag is fine.
fn tag_in_list(ingredient: &Value) -> bool {
    match ingredient {
        Value::Array(items) => items.iter().any(|item| item.as_str().is_some_and(|item| item.starts_with('#'))),
        Value::Object(fields) => {
            let made_of = ["children", "ingredients"].iter().filter_map(|key| fields.get(*key)?.as_array()).flatten();
            made_of.chain(["base", "subtracted", "items"].iter().filter_map(|key| fields.get(*key))).any(tag_in_list)
        }
        _ => false,
    }
}

impl Facts for World<'_> {
    fn item(&self, id: &str) -> bool {
        self.game.items().get(id).is_some()
    }
    fn potion(&self, id: &str) -> bool {
        potions::all_potions().into_iter().any(|potion| potion.namespaced_id() == id)
    }
    fn effect(&self, id: &str) -> bool {
        potions::effect(id).is_some()
    }
    fn stack(&self, stack: &Value) -> bool {
        recipe_result(stack).is_some() && stack.get("components").is_none_or(|parts| self.parts(&stack["id"], parts))
    }
    fn parts(&self, item: &Value, parts: &Value) -> bool {
        // The game knows here which parts there are, and what a file may say about them.
        let recipe = json!({"type": "neoforge:components", "items": item, "components": parts});
        let (Some((items, lists)), Some(parts)) = (self.own(), parts.as_object()) else { return false };
        // What it lets through there, such as a pattern that doesn't exist, it refuses in a command.
        Ingredient::validate_recipe(&recipe, items, "placebo").is_ok()
            && parts.iter().all(|(id, value)| id.starts_with('!') || self.part(lists, id, value))
    }
    fn ingredient(&self, ingredient: &Value) -> bool {
        let recipe = json!({"type": "minecraft:stonecutting", "ingredient": ingredient, "result": {"id": "minecraft:stone"}});
        // Only the tags are different in every world.
        let items = if ingredient.to_string().contains('#') { self.items() } else { self.game.items() };
        // The game takes a tag that isn't there, and a tag in a list. Java doesn't.
        let there = ingredient.as_str().and_then(|text| text.strip_prefix('#')).is_none_or(|tag| items.item_tag_order.contains_key(&registry::full(tag)));
        there && !tag_in_list(ingredient) && Ingredient::validate_recipe(&recipe, items, "placebo").is_ok() && Ingredient::parse(ingredient, items).is_some()
    }
    fn registered(&self, list: &str, id: &str) -> Option<bool> {
        match list {
            "minecraft:item" => Some(self.item(id)),
            "minecraft:potion" => Some(self.potion(id)),
            "minecraft:mob_effect" => Some(self.effect(id)),
            _ => {
                let all = self.game.items().component_registry.ids(list);
                (!all.is_empty()).then(|| all.iter().any(|known| known == id))
            }
        }
    }
    fn tag_empty(&self, list: &str, tag: &str) -> Option<bool> {
        if list == "minecraft:item" {
            return Some(self.items().item_tag_order.get(tag).is_none_or(Vec::is_empty));
        }
        let tags = ::horizon_items::items::load_tags(self.root, list.strip_prefix("minecraft:")?, &self.overlay()).ok()?;
        Some(tags.get(tag).is_none_or(|members| members.is_empty()))
    }
    fn allowed(&self, file: &Value, path: &str) -> bool {
        let Some(conditions) = file.get("neoforge:conditions").filter(|conditions| !conditions.is_null()) else { return true };
        let mut file = json!({"neoforge:conditions": conditions});
        registry::known_conditions(&mut file, self);
        self.conditions.allows_file(&file, path)
    }
    fn potions(&self) -> Vec<String> {
        potions::all_potions().into_iter().map(|potion| potion.namespaced_id().to_string()).collect()
    }
}

fn files(stack: &PackStack) -> Files {
    let folders = registry::folders();
    let folders: Vec<&str> = folders.iter().map(String::as_str).collect();
    let (below, above) = stack.overlay_layers();
    let mut files = Files::new();
    for pack in below.into_iter().chain(above) {
        if let Some(filter) = pack.filter() {
            files.retain(|path, _| !filter.hides_file(path));
        }
        for path in pack.list_kinds(&folders) {
            if let Some(bytes) = pack.read(&path) {
                files.entry(path).or_default().push((pack.id.clone(), bytes));
            }
        }
    }
    files
}

fn say(level: u8, owner: &str, text: &str) {
    match level {
        1 => ::log::error!("[{owner}] {text}"),
        2 => ::log::warn!("[{owner}] {text}"),
        _ => ::log::info!("[{owner}] {text}"),
    }
}

/// Before the game makes the tables of a world that opens or is read anew.
pub fn read(game: &Game<'_>, stack: &PackStack, root: &::std::path::Path) {
    ::mod_placebo::logging::connect(say);
    let conditions = ::horizon_mod_package::enabled::EnabledMods::read(root)
        .map_err(|error| error.to_string())
        .and_then(|inventory| load_conditions::conditions_for_mods(&game.mods, &inventory, Some(&stack.feature_flags)));
    match conditions {
        Ok(conditions) => registry::stage(&files(stack), &World { game, root, stack, conditions, files: OnceCell::new(), items: OnceCell::new() }),
        // The game comes across the same a moment later, and then the world doesn't open.
        Err(error) => ::log::error!("[placebo] The files of the data packs can't be read: {error}"),
    }
}
