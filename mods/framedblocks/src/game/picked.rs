// Picking a frame with Ctrl: `crate::game::block_items::fnr_framedblocks_picked`. Horizon puts all that a mod's block entity saves on the item
// too, though it is there already as components of its own.
use super::*;
use crate::game::api_values::TryIntoApi;

/// What `removeComponentsFromTag` of the original's block entities leaves out.
const KNOWN: [&str; 14] = [
    "camo", "camo_two", "overlay", "glowing", "intangible", "reinforced", "emissive", "updated", "offsets", "face", "flower", "fluid", "overlay_color",
    "first_height",
];
const DATA: &str = "minecraft:block_entity_data";

pub(in crate::game) fn tidy(game: &Game<'_>, [x, y, z]: [i32; 3], stack: &mut ItemStack) {
    let Some(Tag::Compound(saved)) = game.saved_block_entity((x, y, z)) else { return };
    let mut all = components(stack);
    let Some(Tag::Compound(data)) = all.get_mut(&JavaString::from(DATA)) else { return };
    if !matches!(data.get(&JavaString::from("id")), Some(Tag::String(id)) if id.to_string_lossy().starts_with("framedblocks:")) {
        return;
    }
    data.retain(|key, _| !KNOWN.contains(&&*key.to_string_lossy()));
    if data.len() <= 1 {
        all.remove(&JavaString::from(DATA));
    }
    // Also a bookshelf, a shelf or a hopper with nothing in it says what is in it: their items, unlike the game's own, don't say it by themselves.
    let state = game.world.block(x, y, z);
    if state.try_into_api().ok().and_then(::mod_framedblocks::insides::of).is_some() {
        all.entry("minecraft:container".into()).or_insert_with(|| Tag::List(Vec::new()));
    }
    // `FramedDoorBlockEntity`: a door gives the camo of its lower half, then that of the upper one.
    let state = game.world.block(x, y, z);
    if let Some(half) = game.pack.assets.registry.state(state).filter(|s| s.name.ends_with("_door")).and_then(|s| s.properties.get("half")) {
        let upper = half == "upper";
        let other = game.saved_block_entity((x, if upper { y - 1 } else { y + 1 }, z));
        let camo = |saved: Option<&Tag>| saved.cloned().unwrap_or_else(|| Tag::compound([("type", Tag::String("framedblocks:empty".into()))]));
        let own = camo(saved.get(&JavaString::from("camo")));
        let other = camo(other.as_ref().and_then(|saved| saved.get("camo")));
        let both = if upper { vec![other, own] } else { vec![own, other] };
        all.insert("framedblocks:camo_list".into(), Tag::List(both));
    }
    (stack.damage, stack.extra) = item_data::decode_components(Some(&Tag::Compound(all)));
}
