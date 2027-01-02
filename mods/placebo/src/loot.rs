//! `SerializeLootTableCommand`: a loot table as Java writes it back, from the file as it was read.
//!
//! Java reads a table into its own parts and writes those. So it leaves out what's usual, writes ids in full, a list of one thing as
//! that thing, and the fields in an order of its own. Minecraft 26.4 writes tables another way than 26.1.2 did (`condition` and
//! `modifier` for `conditions` and `functions`), and only its own way can be read back, so this writes that. The order was read in
//! 26.4.1's own classes and compared with what they make of its 1473 tables and of a table that has every habit at once
//! (`tests/loot`). The program that asked them is `tools/tries/placebo-beside-java/loot/`.
//!
//! Horizon doesn't keep the order in which a file names its fields. So where Java keeps that (the parts of an entity, what
//! `set_components` sets), ours are in the order of the alphabet.
use mod_api::serde_json::{Map, Value, json};

use crate::json::{Json, java_float};

/// What a field holds.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Table,
    Pool,
    Entry,
    Function,
    Condition,
    Int,
    Float,
    /// A number that grows with an enchantment.
    Levels,
    Entity,
    Item,
    Block,
    Location,
    Damage,
    /// `MobEffectsPredicate`, by the id of the effect.
    Effects,
    /// Things of an entity by their place, each with what the item must be like.
    Held,
    /// Smaller things that are asked: `true`, a range, a group of those.
    Asked,
    /// Like `Asked`, with ranges of numbers with a point.
    AskedFloat,
    /// What must be in an item, by the id of the component.
    Parts,
    /// Numbers by an id.
    Counts,
    /// Words with their colours.
    Text,
    /// The states of a block, by name.
    State,
    Modifier,
    StewEffect,
    Id,
    /// A `HolderSet`.
    Ids,
    Floats,
    /// A list of one is written as that one.
    Few,
    /// Written as it is.
    Raw,
}
use Kind::*;

const POOL: &[&str] = &["entries", "condition", "modifier", "rolls", "bonus_rolls", "name"];
const ENTRY: &[&str] = &["children", "name", "value", "items", "slot_source", "expand", "weight", "quality", "condition", "modifier"];
const FUNCTION: &[&str] = &[
    "condition", "functions", "enchantment", "formula", "parameters", "levels", "options", "only_compatible", "count", "limit", "damage",
    "enchantments", "component", "modifier", "entries", "modifiers", "replace", "source", "include", "exclude", "ops", "block",
    "properties", "destination", "decoration", "zoom", "search_radius", "skip_existing_chunks", "item_filter", "on_pass", "on_fail",
    "name", "lore", "pages", "patterns", "append", "mode", "offset", "size", "entity", "target", "title", "author", "generation",
    "floats", "flags", "strings", "shape", "colors", "fade_colors", "trail", "twinkle", "explosions", "flight_duration", "add",
    "include_additional_cost_component", "loot_table_id", "seed",
];
const PARAMETERS: &[&str] = &["bonusMultiplier", "extra", "probability"];
const CONDITION: &[&str] = &[
    "terms", "term", "predicate", "offsetX", "offsetY", "offsetZ", "scores", "entity", "blocks", "state", "nbt", "components",
    "predicates", "unenchanted_chance", "enchanted_chance", "enchantment", "chances", "clock", "period", "value", "test", "raining",
    "thundering",
];
const NUMBER: &[&str] = &["min", "max", "n", "p", "left", "right", "base", "exponent", "per_level_above_first", "condition", "on_true", "on_false"];
const TEXT: &[&str] = &[
    "text", "translate", "fallback", "with", "keybind", "score", "selector", "separator", "extra", "color", "shadow_color", "bold",
    "italic", "underlined", "strikethrough", "obfuscated", "click_event", "hover_event", "insertion", "font",
];
const ASKED: &[&str] = &[
    // Items, blocks, places and damage.
    "items", "blocks", "fluids", "count", "state", "nbt", "position", "biomes", "structures", "dimension", "smokey", "light", "block",
    "fluid", "can_see_sky", "tags", "id", "expected", "direct_entity", "source_entity", "is_direct", "components", "predicates",
    // Entities.
    "is_on_ground", "is_on_fire", "is_sneaking", "is_sprinting", "is_swimming", "is_flying", "is_baby", "is_in_water", "is_fall_flying",
    "head", "chest", "legs", "feet", "body", "saddle", "mainhand", "offhand", "x", "y", "z", "horizontal", "absolute", "speed",
    "horizontal_speed", "vertical_speed", "fall_distance", "amplifier", "duration", "ambient", "visible", "level", "food", "saturation",
    "gamemode", "stats", "recipes", "advancements", "looking_at", "input", "forward", "backward", "left", "right", "jump", "sneak",
    "sprint", "any_of", "all_of", "none_of", "has_raid", "is_captain", "blocks_set_on_fire", "entity_struck",
    // What's in an item.
    "enchantments", "levels", "min", "max",
];

impl Kind {
    /// The order of the fields. Any other comes after these.
    fn order(self) -> &'static [&'static str] {
        match self {
            Table => &["type", "random_sequence", "pools", "modifier"],
            Pool => POOL,
            Entry => ENTRY,
            Function => FUNCTION,
            Condition => CONDITION,
            Int | Float | Levels => NUMBER,
            Item | Block | Location | Damage | Held | Asked | AskedFloat => ASKED,
            Text => TEXT,
            Modifier => &["id", "attribute", "operation", "amount", "slot"],
            StewEffect => &["type", "duration"],
            _ => PARAMETERS,
        }
    }

    /// What's in field `key` of this. `does` says which kind of function, condition or number it is.
    fn field(self, does: &str, key: &str) -> Kind {
        match (self, key) {
            (Table | Entry | Function | Condition | Int | Float | Levels | StewEffect, "type") => Id,
            (Table, "random_sequence") => Id,
            (Table, "pools") => Pool,
            (Pool, "entries") | (Entry, "children") => Entry,
            (Table | Pool | Entry | Function, "modifier") | (Function, "functions" | "on_pass" | "on_fail") => Function,
            (Pool | Entry | Function, "condition") | (Condition, "terms" | "term") => Condition,
            (Pool, "rolls") => Int,
            (Pool, "bonus_rolls") => Float,
            (Entry, "name") => Id,
            (Entry, "items") => Ids,
            (Entry, "value") => Table,
            (Function, _) => function(does, key),
            (Condition, _) => condition(does, key),
            (Int | Float, "min" | "max" | "left" | "right" | "base" | "exponent" | "input" | "on_true" | "on_false") => self,
            (Int, "n") => Int,
            (Int, "p") => Float,
            (Int | Float, "condition") => Condition,
            (Int | Float, "amount") => Levels,
            (Float, "value") | (Levels, _) => Float,
            (Item, "items") | (Block, "blocks") | (Location, "biomes" | "structures") | (Asked, "fluids" | "enchantments") => Ids,
            (Item | Block, "components") => Raw,
            (Item | Block, "predicates") => Parts,
            (Parts, "custom_data") => Raw,
            (Parts, _) => Asked,
            (Counts, _) => Int,
            (Text, "font") => Id,
            (Text, "extra" | "with" | "separator") => Text,
            (Block | Asked, "state") => State,
            (Location, "position") => AskedFloat,
            (Location, "dimension") => Id,
            (Location, "block") => Block,
            (Damage, "direct_entity" | "source_entity") | (Asked, "looking_at" | "entity_struck") => Entity,
            (Entity, "vehicle" | "passenger" | "targeted_entity") => Entity,
            (Entity, "location" | "stepping_on" | "movement_affected_by") => Location,
            (Entity, "equipment" | "slots") => Held,
            (Entity, "entity_type") => Ids,
            (Entity, "effects") => Effects,
            (Entity, "distance" | "movement") => AskedFloat,
            (Entity, "components" | "nbt") => Raw,
            (Held, _) => Item,
            (Asked, "id") => Id,
            (Asked, "saturation") | (AskedFloat, _) => AskedFloat,
            (Item | Block | Location | Damage | Effects | Entity | Asked, _) => Asked,
            (Modifier, "id" | "attribute") => Id,
            (Modifier, "amount") => Float,
            (Modifier, "slot") => Few,
            (StewEffect, "duration") => Int,
            _ => Raw,
        }
    }

    /// Whether Java leaves the field out, because it's what a missing field means.
    fn usual(self, key: &str, value: &Value) -> bool {
        let is = |number: f64| value.as_f64() == Some(number);
        let id = |id: &str| value.as_str().is_some_and(|value| short(value) == id);
        match (self, key) {
            (Table, "type") => id("generic"),
            (Table, "pools") | (Function, "enchantments" | "effects") => {
                value.as_array().is_some_and(Vec::is_empty) || value.as_object().is_some_and(Map::is_empty)
            }
            (Pool, "bonus_rolls") | (Entry, "quality") | (Function, "limit" | "offset" | "seed") => is(0.0),
            (Condition, "offsetX" | "offsetY" | "offsetZ") => is(0.0),
            (Pool, "name") => value.as_str().is_some_and(|name| name.starts_with("custom#")),
            (Entry, "weight") => is(1.0),
            (Entry, "expand") | (Function, "add" | "include_additional_cost_component") => value == false,
            (Function, "only_compatible" | "skip_existing_chunks" | "use_input_count" | "replace") => value == true,
            (Function, "zoom") => is(2.0),
            (Function, "search_radius") => is(50.0),
            (Function, "decoration") => id("woodland_mansion"),
            (Function, "target") => id("custom_name"),
            _ => false,
        }
    }
}

fn function(does: &str, key: &str) -> Kind {
    match (does, key) {
        ("set_count", "count") | ("enchant_with_levels", "levels") | ("limit_count", "limit") => Int,
        ("set_ominous_bottle_amplifier", "amplifier") | ("set_random_dyes", "number_of_dyes") => Int,
        ("enchanted_count_increase", "count") | ("set_damage", "damage") => Float,
        ("set_enchantments", "enchantments") => Counts,
        (_, "name" | "lore") => Text,
        ("set_stew_effect", "effects") => StewEffect,
        ("set_attributes", "modifiers") => Modifier,
        ("set_contents", "entries") => Entry,
        ("filtered", "item_filter") => Item,
        (_, "options" | "destination") => Ids,
        (_, "enchantment" | "formula" | "include" | "exclude" | "block" | "decoration" | "item" | "component" | "loot_table_id") => Id,
        ("set_potion", "id") => Id,
        _ => Raw,
    }
}

fn condition(does: &str, key: &str) -> Kind {
    match (does, key) {
        ("entity_properties", "predicate") => Entity,
        ("location_check", "predicate") => Location,
        ("damage_source_properties", "predicate") => Damage,
        (_, "predicate") => Item,
        (_, "enchantment" | "clock") => Id,
        (_, "blocks") => Ids,
        (_, "state") => State,
        (_, "predicates") => Parts,
        (_, "chance" | "unenchanted_chance") => Float,
        (_, "enchanted_chance") => Levels,
        (_, "chances") => Floats,
        ("float_value_check", "value" | "test") => Float,
        (_, "value" | "test" | "scores") => Int,
        _ => Raw,
    }
}

fn short(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// `Identifier`s are written in full.
fn full(id: &str) -> String {
    match id.strip_prefix('#') {
        _ if id.contains(':') => id.to_owned(),
        Some(tag) => format!("#minecraft:{tag}"),
        None => format!("minecraft:{id}"),
    }
}

/// `Codec.FLOAT`: the number Java has kept of it.
fn float(value: &Value) -> Json {
    let kept = value.as_f64().map_or(0.0, |value| value as f32);
    // As few digits as give this number back.
    Json::Plain(java_float(kept).parse::<f64>().map_or(Value::Null, |digits| json!(digits)))
}

/// `Codec.INT` cuts off what's behind the point.
fn whole(value: &Value) -> Json {
    Json::Plain(value.as_f64().map_or(Value::Null, |value| json!(value as i32)))
}

/// The place of a name in Java's `HashMap` of 16 places, in which the states of a block wait to be written.
fn place(name: &str) -> i32 {
    let hash = name.encode_utf16().fold(0i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)));
    (hash ^ ((hash as u32) >> 16) as i32) & 15
}

fn write(value: Value, kind: Kind) -> Json {
    match (kind, value) {
        (Raw, value) => value.into(),
        (Id | Ids | Table | Function | Condition | Int | Float, Value::String(id)) => Json::Plain(full(&id).into()),
        (Int, value @ Value::Number(_)) => whole(&value),
        (Float | Levels | Floats | AskedFloat, value @ Value::Number(_)) => float(&value),
        // Sets, and functions one after the other, are written without a list when there's one.
        (Ids | Table | Function | Condition | Few, Value::Array(mut list)) if list.len() == 1 => write(list.remove(0), kind),
        (_, Value::Array(list)) => Json::List(list.into_iter().map(|one| write(one, kind)).collect()),
        (_, Value::Object(fields)) => object(fields, kind),
        (_, other) => other.into(),
    }
}

fn object(mut fields: Map<String, Value>, kind: Kind) -> Json {
    let does = fields.get("type").and_then(Value::as_str).map(short).unwrap_or_default().to_owned();
    // Functions one after the other are written as a list, unless a condition goes with them.
    if kind == Function && does == "sequence" && !fields.contains_key("condition") && fields.get("functions").is_some_and(Value::is_array) {
        return write(fields.remove("functions").unwrap_or_default(), Function);
    }
    if kind == Asked || kind == AskedFloat {
        // A range from a number to that same number is written as the number.
        if fields.len() == 2 && fields.contains_key("min") && fields.get("min") == fields.get("max") {
            return write(fields.remove("min").unwrap_or_default(), kind);
        }
    }
    if kind == State {
        let mut fields: Vec<_> = fields.into_iter().map(|(name, value)| (name, value.into())).collect();
        fields.sort_by_key(|(name, _)| place(name));
        return Json::Object(fields);
    }
    // Text without anything else to it is written as that text.
    if kind == Text && fields.len() == 1 && fields.contains_key("text") {
        return fields.remove("text").unwrap_or_default().into();
    }
    let ids = matches!(kind, Entity | Effects | Parts | Counts);
    let order = kind.order();
    let mut written: Vec<(String, Json)> = fields
        .into_iter()
        .filter(|(key, value)| !kind.usual(key, value))
        .map(|(key, value)| {
            let holds = if kind == Table && key == "pools" { return (key, pools(value)) } else { kind.field(&does, short(&key)) };
            (if ids { full(&key) } else { key }, write(value, holds))
        })
        .collect();
    let typed = !matches!(kind, Table | StewEffect);
    written.sort_by_key(|(key, _)| match order.iter().position(|one| one == key) {
        Some(place) => place,
        None if typed && key == "type" => usize::MAX,
        None => order.len(),
    });
    Json::Object(written)
}

/// NeoForge gives every pool of a table a name.
fn pools(value: Value) -> Json {
    let Value::Array(mut list) = value else { return value.into() };
    let alone = list.len() == 1;
    for (place, pool) in list.iter_mut().enumerate() {
        if let Value::Object(fields) = pool {
            fields.entry("name").or_insert_with(|| if alone { "main".into() } else { format!("pool{place}").into() });
        }
    }
    Json::List(list.into_iter().map(|pool| write(pool, Pool)).collect())
}

/// The table as the original's command writes it to its file.
pub fn written(table: Value) -> String {
    write(table, Table).pretty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json;

    /// Minecraft's own classes don't give pools a name, as NeoForge does.
    fn without_names(text: &str) -> String {
        let named = |line: &&str| {
            let name = line.trim().strip_prefix("\"name\": \"").and_then(|name| name.strip_suffix('"'));
            name.is_some_and(|name| name == "main" || name.strip_prefix("pool").is_some_and(|n| n.parse::<u8>().is_ok()))
        };
        text.lines().filter(|line| !named(line)).collect::<Vec<_>>().join("\n").replace(",\n        }", "\n        }").replace(",\n                        }", "\n                        }")
    }

    #[test]
    fn a_table_with_every_habit_is_written_as_java_wrote_it() {
        let read = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        let ours = without_names(&written(read(include_str!("../tests/loot/in.json"))));
        assert_eq!(ours, include_str!("../tests/loot/java.json").trim_end());
        assert_eq!(written(json!({})), "{}");
        assert_eq!(written(json!({"type": "chest", "pools": [], "random_sequence": "x"})), "{\n    \"type\": \"minecraft:chest\",\n    \"random_sequence\": \"minecraft:x\"\n}");
        let pools = written(json!({"pools": [{"rolls": 1, "entries": []}, {"rolls": 1, "entries": [], "name": "mine"}]}));
        assert!(pools.contains("\"rolls\": 1,\n            \"name\": \"pool0\"\n") && pools.contains("\"mine\""), "{pools}");
    }

    /// All of Minecraft's own tables, beside what its own classes make of them. `PLACEBO_TABLES` is the folder with 26.4.1's
    /// `loot_table`, `PLACEBO_JAVA` the one with what Java wrote (`tools/tries/placebo-beside-java/loot/LootDump.java` makes it).
    #[test]
    fn all_of_minecrafts_tables_are_written_as_java_wrote_them() {
        let (Ok(own), Ok(java)) = (std::env::var("PLACEBO_TABLES"), std::env::var("PLACEBO_JAVA")) else { return };
        let mut folders = vec![std::path::PathBuf::from(&own)];
        let (mut same, mut other) = (0, Vec::new());
        while let Some(folder) = folders.pop() {
            for file in std::fs::read_dir(folder).unwrap() {
                let file = file.unwrap().path();
                if file.is_dir() {
                    folders.push(file);
                    continue;
                }
                let name = file.strip_prefix(&own).unwrap();
                let ours = without_names(&written(serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap()));
                let theirs = std::fs::read_to_string(std::path::Path::new(&java).join(name)).unwrap();
                // Java writes enchantments in another order every time it starts.
                let sorted = |text: &str| {
                    let mut lines: Vec<String> = text.lines().map(|line| line.trim_end_matches(',').to_owned()).collect();
                    lines.sort();
                    lines
                };
                if ours == theirs || theirs.contains("\"enchantments\": {") && sorted(&ours) == sorted(&theirs) {
                    same += 1;
                } else {
                    other.push((name.display().to_string(), ours.lines().zip(theirs.lines()).find(|(a, b)| a != b).map(|(a, b)| format!("{a} | {b}"))));
                }
            }
        }
        eprintln!("{same} the same");
        assert!(other.is_empty(), "{other:#?}");
    }
}
