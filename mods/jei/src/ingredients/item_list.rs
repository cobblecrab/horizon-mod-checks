//! Every item in the list, from the creative tabs: `ItemStackListFactory`.
use super::items::Items;
use super::{component, item};
use crate::api::{Uid, UidContext};
use mod_api::Compound;
use mod_api::ClientHost;
use mod_api::{CreativeModeTabInfo, ItemStack, Tag};
use std::collections::{HashMap, HashSet};

/// The tabs that aren't a category (`CreativeModeTab.Type`).
const NOT_A_CATEGORY: [&str; 4] = ["minecraft:search", "minecraft:hotbar", "minecraft:inventory", "minecraft:survival_inventory"];

/// The creative tabs that are a category.
pub fn category_tabs(host: &dyn ClientHost) -> Vec<CreativeModeTabInfo> {
    tabs_and_search(host).0
}

/// The category tabs, and everything the search tab shows.
fn tabs_and_search(host: &dyn ClientHost) -> (Vec<CreativeModeTabInfo>, Vec<ItemStack>) {
    match host.built_creative_tabs().or_else(|_| host.creative_tabs()) {
        Ok(tabs) => {
            let (others, categories): (Vec<_>, Vec<_>) = tabs.tabs.into_iter().partition(|tab| NOT_A_CATEGORY.contains(&tab.id.to_string().as_str()));
            let search = others.into_iter().find(|tab| tab.id.to_string() == "minecraft:search");
            (categories, search.map(|tab| tab.display_items).unwrap_or_default())
        }
        Err(error) => {
            crate::log::error(format_args!("The creative tabs can't be read, so the ingredient list is empty: {error:?}"));
            Default::default()
        }
    }
}

/// `getSearchTabDisplayItems`, as far as no tab shows them: the enchanted books below their highest level.
/// Horizon keeps them only in the search tab, and they belong to the first tab that shows their item.
fn only_in_search(tabs: &[CreativeModeTabInfo], search: Vec<ItemStack>, uid: &dyn Fn(&ItemStack) -> Uid) -> HashMap<usize, Vec<ItemStack>> {
    let shown: HashSet<Uid> = tabs.iter().flat_map(|tab| &tab.display_items).map(uid).collect();
    let mut out: HashMap<usize, Vec<ItemStack>> = HashMap::new();
    for stack in search {
        if !shown.contains(&uid(&stack))
            && let Some(at) = tabs.iter().position(|tab| tab.display_items.iter().any(|other| other.item() == stack.item()))
        {
            out.entry(at).or_default().push(stack);
        }
    }
    out
}

/// The list, in the order of the creative tabs.
pub fn create(host: &dyn ClientHost, items: &Items) -> Vec<ItemStack> {
    let uid = |stack: &ItemStack| items.uid(host, stack, UidContext::Ingredient);
    let mut list: Vec<ItemStack> = Vec::new();
    let mut known: HashSet<Uid> = HashSet::new();
    let config = crate::config::get();
    let hidden_items = config.cheating.show_hidden;
    let (tabs, search) = tabs_and_search(host);
    let mut only_in_search = only_in_search(&tabs, search, &uid);
    for (at, tab) in tabs.into_iter().enumerate().filter(|(_, tab)| !crate::net::is_hidden_tab(&tab.id)) {
        // The operator tab is only filled when the game's own option for it is on.
        if tab.display_items.is_empty() && tab.id.to_string() != "minecraft:op_blocks" {
            crate::log::warn(format_args!("Item Group has no display items and no search tab display items. Items from this group will be missing from the JEI ingredient list. {}", tab.display_name));
        }
        for stack in tab.display_items.into_iter().chain(only_in_search.remove(&at).unwrap_or_default()) {
            if known.insert(uid(&stack)) {
                list.push(stack);
            }
        }
    }
    if hidden_items {
        for key in host.item_keys() {
            let stack = ItemStack::of(key);
            if key.id(host) != "minecraft:air" && known.insert(uid(&stack)) {
                list.push(stack);
            }
        }
    }
    let add = |list: &mut Vec<ItemStack>, known: &mut HashSet<Uid>, samples: Vec<ItemStack>, mut at: usize| {
        for sample in samples {
            if known.insert(uid(&sample)) {
                list.insert(at, sample);
                at += 1;
            }
        }
    };
    if let Some(star) = item(host, "minecraft:firework_star")
        && let Some(at) = list.iter().position(|stack| stack.item() == star && !has_colors(host, stack))
    {
        let plain = list.remove(at);
        known.remove(&uid(&plain));
        add(&mut list, &mut known, stars(host), at);
    }
    if let Some(rocket) = item(host, "minecraft:firework_rocket")
        && let Some(at) = list.iter().position(|stack| stack.item() == rocket)
    {
        add(&mut list, &mut known, rockets(host), at + 1);
    }
    list
}

fn has_colors(host: &dyn ClientHost, star: &ItemStack) -> bool {
    let Some(Tag::Compound(explosion)) = component(host, star, "minecraft:firework_explosion") else { return false };
    match explosion.get(&"colors".into()) {
        Some(Tag::IntArray(colors)) => !colors.is_empty(),
        Some(Tag::List(colors)) => !colors.is_empty(),
        _ => false,
    }
}

const RED: i32 = 0xB3_312C;
const BLUE: i32 = 0x25_3192;
const YELLOW: i32 = 0xDE_CF2A;
const WHITE: i32 = 0xF0_F0F0;

/// One firework, as its component is saved. What is usual isn't written.
pub fn explosion(shape: &str, colors: &[i32], fade: &[i32], trail: bool, twinkle: bool) -> Tag {
    let mut out = Compound::new();
    out.insert("shape".into(), Tag::String(shape.into()));
    for (name, colors) in [("colors", colors), ("fade_colors", fade)] {
        if !colors.is_empty() {
            out.insert(name.into(), Tag::IntArray(colors.to_vec()));
        }
    }
    for (name, on) in [("has_trail", trail), ("has_twinkle", twinkle)] {
        if on {
            out.insert(name.into(), Tag::Byte(1));
        }
    }
    Tag::Compound(out)
}

/// `FireworkStarIngredientFactory.createExplosions`.
pub fn explosions() -> Vec<Tag> {
    let mut out: Vec<Tag> = ["small_ball", "large_ball", "star", "creeper", "burst"].map(|shape| explosion(shape, &[RED], &[], false, false)).into();
    out.push(explosion("small_ball", &[BLUE], &[], true, false));
    out.push(explosion("small_ball", &[YELLOW], &[], false, true));
    out.push(explosion("small_ball", &[RED, BLUE], &[], false, false));
    out.push(explosion("small_ball", &[RED, BLUE], &[YELLOW, WHITE], true, true));
    out
}

/// A stack of `id` with one component.
pub fn with_component(host: &dyn ClientHost, id: &str, name: &str, value: Tag) -> Option<ItemStack> {
    let mut stack = ItemStack::of(item(host, id)?);
    let mut patch = Compound::new();
    patch.insert(name.into(), value);
    stack.set_components(patch).ok()?;
    Some(stack)
}

fn stars(host: &dyn ClientHost) -> Vec<ItemStack> {
    explosions().into_iter().filter_map(|explosion| with_component(host, "minecraft:firework_star", "minecraft:firework_explosion", explosion)).collect()
}

/// A rocket that flies this long and has these fireworks in it.
pub fn rocket(host: &dyn ClientHost, duration: i8, explosions: &[Tag]) -> Option<ItemStack> {
    let mut fireworks = Compound::new();
    if duration != 0 {
        fireworks.insert("flight_duration".into(), Tag::Byte(duration));
    }
    if !explosions.is_empty() {
        fireworks.insert("explosions".into(), Tag::List(explosions.to_vec()));
    }
    with_component(host, "minecraft:firework_rocket", "minecraft:fireworks", Tag::Compound(fireworks))
}

/// `FireworkRocketIngredientFactory`: each duration plain and with fireworks.
fn rockets(host: &dyn ClientHost) -> Vec<ItemStack> {
    let all = explosions();
    let (simple, decorated) = (&all[0], &all[all.len() - 1]);
    let decorations = [vec![simple.clone()], vec![decorated.clone()], vec![simple.clone(), decorated.clone()]];
    (1..=3).zip(decorations).flat_map(|(duration, explosions)| [rocket(host, duration, &[]), rocket(host, duration, &explosions)]).flatten().collect()
}
