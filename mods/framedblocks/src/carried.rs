//! What a framed block keeps, on its item: the original's data components. A block that is put down takes it over, and a block that is
//! picked up or dropped with its camos gives it back.
use crate::blueprint;
use crate::camo::Camo;
use crate::entity::Placed;
use crate::frame::{Frame, Special};
use crate::like;
use crate::states;
use crate::tables::tables;
use crate::tools::colored;

use mod_api::{BlockState, Components, Compound, Host, HostBlockStates, ItemStack, ServerHost, Tag, Text};

const CAMOS: &str = "framedblocks:camo_list";
const CONFIG: &str = "framedblocks:frame_config";
const OVERLAY: &str = "framedblocks:block_overlay";
const RINGS: &str = "framedblocks:target_color";
const PLANT: &str = "framedblocks:potted_flower";
const HALVED: &str = "framedblocks:adjustable_double_block";
const PUSHED: &str = "framedblocks:collapsible_block";
const COPYCAT: &str = "framedblocks:collapsible_copycat_block";

fn part<'a>(stack: &'a ItemStack, name: &str) -> Option<&'a Tag> {
    stack.components().map(Components::as_nbt)?.get(&name.into())
}

fn text(tag: &Tag) -> Option<String> {
    if let Tag::String(text) = tag { Some(text.to_string_lossy()) } else { None }
}

/// `DC_TYPE_CAMO_LIST`: one for each half, `None` for a half with nothing in it. No list at all is an empty one.
pub fn camos(host: &dyn Host, stack: &ItemStack) -> Vec<Option<Camo>> {
    let Some(Tag::List(camos)) = part(stack, CAMOS) else { return Vec::new() };
    camos.iter().map(|camo| Camo::of(host, camo)).collect()
}

/// An item like `stack`, with nothing of its own, that holds `camos`.
pub fn filled(host: &dyn Host, stack: &ItemStack, camos: &[Camo]) -> Option<ItemStack> {
    let camos: Vec<Tag> = camos.iter().map(|camo| Tag::Compound(camo.write(&host.block_states()))).collect();
    let mut saved = stack.to_saved_nbt(host)?;
    saved.insert("components".into(), Tag::Compound([(CAMOS.into(), Tag::List(camos))].into()));
    ItemStack::from_saved_nbt(host, &saved)
}

/// `applyImplicitComponents`: the frame that was just put down with `stack` is as the item says, also when it says nothing.
/// `upper`: it is the upper half of a door, which gets the second camo.
pub fn put(host: &mut dyn ServerHost, placed: &mut Placed, stack: &ItemStack, upper: bool) {
    let mut frame = frame(host, stack, placed.frame.special.clone());
    if upper {
        frame.camos.swap(0, 1);
    }
    if !placed.block.double() {
        frame.camos[1] = None;
    }
    placed.change(host, |now| *now = frame);
    crate::tank::fill(host, placed, stack);
    forget(host, placed);
}

/// What the block took over from the item isn't kept a second time beside it, or an emptied tank would drop full: the end of
/// `BlockEntity.applyComponents`.
fn forget(host: &mut dyn ServerHost, placed: &Placed) {
    let Some(entity) = host.block_entity(placed.level, placed.pos) else { return };
    let Some(mut data) = entity.data(host) else { return };
    let Some(Tag::Compound(mut parts)) = data.remove(&"components".into()) else { return };
    if !without_ours(&mut parts) {
        return;
    }
    if !parts.is_empty() {
        data.insert("components".into(), Tag::Compound(parts));
    }
    if let Err(error) = entity.replace_data(host, data) {
        say!("[{}] couldn't tidy up a block: {error:?}", crate::ID);
    }
}

/// Takes out the components of this mod. Whether there were any.
fn without_ours(parts: &mut Compound) -> bool {
    let before = parts.len();
    *parts = std::mem::take(parts).into_iter().filter(|(name, _)| !name.to_string_lossy().starts_with("framedblocks:")).collect();
    parts.len() != before
}

/// What is on `stack`. `special`: what its kind of block keeps when the item doesn't say.
pub fn frame(host: &dyn Host, stack: &ItemStack, mut special: Special) -> Frame {
    let mut camos = camos(host, stack).into_iter();
    let (first, second) = (camos.next().flatten(), camos.next().flatten());
    let on = |name: &str| part(stack, CONFIG).and_then(|config| config.get(name)).is_some_and(|on| matches!(on, Tag::Byte(1)));
    let int = |tag: Option<&Tag>| if let Some(Tag::Int(value)) = tag { Some(*value) } else { None };
    match &mut special {
        Special::Rings(color) => *color = part(stack, RINGS).and_then(text).and_then(|name| blueprint::dye(&name)).unwrap_or(14),
        Special::Plant(plant) => {
            if let Some(id) = part(stack, PLANT).and_then(text).filter(|id| id != "minecraft:air") {
                *plant = host.block_key(&id);
            }
        }
        Special::Halved(height) => *height = int(part(stack, HALVED)).unwrap_or(*height),
        Special::Pushed(offsets) => {
            let whole = part(stack, PUSHED).and_then(|pushed| pushed.get("offsets"));
            *offsets = int(whole.or_else(|| part(stack, COPYCAT))).unwrap_or(*offsets);
        }
        Special::None | Special::Owned(_) | Special::Held { .. } => {}
    }
    Frame {
        camos: [first, second],
        overlay: part(stack, OVERLAY).and_then(text),
        glowing: on("glowing"),
        intangible: on("intangible"),
        reinforced: on("reinforced"),
        emissive: on("emissive"),
        special,
    }
}

/// The item's own `block_state`.
pub fn properties(stack: &ItemStack) -> Vec<(String, String)> {
    let Some(Tag::Compound(state)) = part(stack, "minecraft:block_state") else { return Vec::new() };
    state.iter().filter_map(|(name, value)| Some((name.to_string_lossy(), text(value)?))).collect()
}

/// `collectImplicitComponents`: `state` is the block's at `at`, and `saved` what it keeps.
pub fn given(state: Option<BlockState>, at: Option<(&str, [i32; 3])>, saved: &Compound) -> Compound {
    let get = |name: &str| saved.get(&name.into());
    let known = state.and_then(states::known).map(|(number, own)| (&tables().blocks[usize::from(number)], own));
    let mut camos: Vec<Tag> = ["camo", "camo_two"].into_iter().filter_map(|half| get(half).cloned()).collect();
    // `CamoList.of`: a single empty one is no camo at all.
    if let [Tag::Compound(only)] = &camos[..]
        && only.get(&"type".into()).and_then(text).is_some_and(|kind| kind == "framedblocks:empty")
    {
        camos.clear();
    }
    // A door has two frames, and its item the camos of both.
    if let Some((state, (level, pos))) = state.zip(at)
        && let Some(both) = like::both_halves(level, pos, state, get("camo"))
    {
        camos = both;
    }
    let mut parts = Compound::new();
    parts.insert(CAMOS.into(), Tag::List(camos));
    let flags = ["glowing", "intangible", "reinforced", "emissive"].map(|name| (name, matches!(get(name), Some(Tag::Byte(1)))));
    if flags.iter().any(|(_, on)| *on) {
        parts.insert(CONFIG.into(), Tag::Compound(flags.map(|(name, on)| (name.into(), Tag::Byte(on.into()))).into()));
    }
    if let Some(overlay) = get("overlay") {
        parts.insert(OVERLAY.into(), overlay.clone());
    }
    if let Some(Tag::Int(color)) = get("overlay_color") {
        parts.insert(RINGS.into(), Tag::String(blueprint::dye_name(u8::try_from(*color).unwrap_or(0)).into()));
    }
    if let Some(plant) = get("flower").filter(|id| text(id).is_some_and(|id| id != "minecraft:air")) {
        parts.insert(PLANT.into(), plant.clone());
    }
    if let Some(height) = get("first_height") {
        parts.insert(HALVED.into(), height.clone());
    }
    if let Some(fluid @ Tag::Compound(parts_of)) = get(crate::tank::FLUID)
        && !parts_of.is_empty()
    {
        parts.insert(crate::tank::CONTENTS.into(), fluid.clone());
    }
    match (get("offsets"), known) {
        (Some(offsets), Some((block, _))) if block.id == "framedblocks:framed_collapsible_copycat_block" => {
            parts.insert(COPYCAT.into(), offsets.clone());
        }
        (Some(offsets), Some((block, own))) => {
            parts.insert(PUSHED.into(), Tag::Compound([("offsets".into(), offsets.clone())].into()));
            // The side it is pushed in from goes with it.
            let state = ["face", "rot_split_line"].into_iter().filter_map(|name| Some((name.into(), Tag::String(block.get(own, name)?.into()))));
            parts.insert("minecraft:block_state".into(), Tag::Compound(state.collect()));
        }
        _ => {}
    }
    parts
}

/// `CamoPrinter.printCamo`.
fn name(host: &dyn Host, camo: Option<&Camo>) -> Text {
    let block = camo.and_then(|camo| camo.name(host));
    match block {
        Some(key) => colored(Text::translate(key, vec![]), "white"),
        None => colored(Text::translate("desc.framedblocks.camo_tooltip.block.none", vec![]), "red"),
    }
}

/// `CamoPrinter.printCamoList`: what is said about the blocks in an item. Nothing for an empty one.
pub fn told(host: &dyn Host, camos: &[Option<Camo>]) -> Vec<Text> {
    if camos.iter().all(Option::is_none) {
        return Vec::new();
    }
    let gold = |key: &str, text: Text| colored(Text::translate(format!("desc.framedblocks.block.{key}"), vec![text]), "gold");
    match camos {
        [one] => vec![gold("stored_camo", name(host, one.as_ref()))],
        [one, two] => {
            let both = [one, two].map(|camo| name(host, camo.as_ref())).into();
            vec![gold("stored_camo_multi", colored(Text::translate("desc.framedblocks.camo_tooltip.double_camo_separator", both), "gold"))]
        }
        more => {
            let bullet = |camo: &Option<Camo>| Text::translate("desc.framedblocks.generic.bullet", vec![name(host, camo.as_ref())]);
            std::iter::once(gold("stored_camo_multi", Text::literal(""))).chain(more.iter().map(bullet)).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_forgets_what_it_took_over_from_its_item() {
        let mut parts = Compound::new();
        parts.insert(CAMOS.into(), Tag::Byte(1));
        parts.insert(crate::tank::CONTENTS.into(), Tag::Byte(1));
        parts.insert("minecraft:rarity".into(), Tag::Byte(1));
        assert!(without_ours(&mut parts));
        assert_eq!(parts.keys().map(|name| name.to_string_lossy()).collect::<Vec<_>>(), ["minecraft:rarity"]);
        assert!(!without_ours(&mut parts));
    }
}
