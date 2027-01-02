//! Which picture an item gets. The item files name two colours that no picture uses: a mark, and the number of the picture this module gives
//! out. `src/game/items.rs` finds the mark and puts the picture there. That way it also works for an item inside a bundle.
use crate::draw::{game, item};
use crate::tables::tables;
use crate::{applicator, banner, entity, overlays, roller, settings, states, tank};

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use mod_api::{ClientHost, Host, ItemKey, ItemStack, ItemTintSourceEvent, LoopSide, Tag};

pub const SOURCE: &str = "framedblocks:picture";
/// The second colour of an item of ours; the picture's number is the third. The colours of the item files, `assets.py` writes them.
pub const MARK: i32 = 0xFF46_4E52_u32 as i32;
/// Instead of a number: the item stays as its file has it.
const NOTHING: u32 = 0;
/// How many pictures are kept, and how many of the rest: those are made again when they are needed.
const ROOM: usize = 4096;
const PASSING: usize = 64;

pub struct Picture {
    pub number: u32,
    /// The item's own look stays, and this comes on top.
    pub on_top: bool,
    pub drawn: Vec<item::Drawn>,
    /// From here on they are the cloth of a banner.
    pub cloth: Option<usize>,
    /// Kept for as long as the game's pictures stay the same.
    pub lasting: bool,
}

/// What an item looks like depends on this: which one it is, and what it keeps.
type Key = (ItemKey, String);

#[derive(Default)]
struct Known {
    /// How often other pictures came for the whole game.
    count: u32,
    last: u32,
    numbers: HashMap<Key, u32>,
    pictures: HashMap<u32, Arc<Picture>>,
    passing: VecDeque<(Key, Arc<Picture>)>,
}

static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

pub fn picture(number: i32) -> Option<Arc<Picture>> {
    let number = number as u32 & 0x00FF_FFFF;
    let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.as_ref()?;
    known.pictures.get(&number).or_else(|| known.passing.iter().map(|(_, picture)| picture).find(|picture| picture.number == number)).cloned()
}

pub fn answer(host: &dyn ClientHost, event: &mut ItemTintSourceEvent<'_>) {
    if event.source == SOURCE {
        event.color = 0xFF00_0000 | number(host, event.stack).unwrap_or(NOTHING);
    }
}

/// The sides of an item of ours. `None`: it looks like its file.
pub fn sides(host: &dyn ClientHost, stack: &ItemStack) -> Option<Arc<Picture>> {
    picture(number(host, stack)? as i32).filter(|picture| !picture.on_top)
}

fn number(host: &dyn ClientHost, stack: &ItemStack) -> Option<u32> {
    let (_, count) = game::game()?;
    // The number of the framed block it puts down; the roller and the applicator have none.
    let block = host.item_block(stack.item()).and_then(states::number);
    let tool = |id| block.is_none() && entity::is(host, stack, id);
    let parts = stack.components().map(mod_api::Components::as_nbt);
    let part = |name: &str| parts.and_then(|parts| item::part(parts, name));
    let camos = part("framedblocks:camo_list").filter(|_| settings::on(settings::Set::CamoOnItems));
    let covering = match part("framedblocks:block_overlay").filter(|_| settings::on(settings::Set::CamoOnItems)) {
        Some(Tag::String(id)) => Some(id.to_string_lossy().to_string()),
        _ => None,
    };
    let kept = item::Kept { camos, rings: part("framedblocks:target_color"), fluid: part(tank::CONTENTS), overlay: covering.as_deref() };
    // Another one as soon as the overlay is read again.
    let cover = kept.overlay.and_then(overlays::cover).map(|cover| cover.number);
    let overlay = tool(roller::ROLLER).then(|| roller::overlay(stack)).flatten();
    let window = tool(applicator::APPLICATOR).then(|| Window::of(host, stack)).flatten();
    let says = match (&overlay, &window) {
        (Some(overlay), _) => overlay.clone(),
        (_, Some(window)) => format!("{window:?}"),
        _ if kept.camos.is_none() && kept.rings.is_none() && kept.fluid.is_none() && cover.is_none() => String::new(),
        _ => format!("{:?}{:?}{:?}{cover:?}", kept.camos, kept.rings, kept.fluid),
    };
    let key = (stack.item(), says);
    {
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let known = known.get_or_insert_default();
        if known.count != count {
            *known = Known { count, last: known.last, ..Known::default() };
        }
        let passing = || known.passing.iter().find(|(passing, _)| *passing == key).map(|(_, picture)| picture.number);
        if let Some(number) = known.numbers.get(&key).copied().or_else(passing) {
            return Some(number);
        }
    }
    let (on_top, drawn) = match (overlay, window) {
        (Some(overlay), _) => (true, overlays::with(LoopSide::Client, &overlay, |overlay| item::paint(&overlay.solid, overlay.color(host)))?),
        (_, Some(window)) => (true, window.drawn()?),
        _ => {
            let block = block?;
            let mut drawn = item::block(block, kept, &|id| host.block_key(id))?;
            drawn.extend(tank::on_item(host, block, kept));
            (false, drawn)
        }
    };
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.as_mut().filter(|known| known.count == count)?;
    known.last += 1;
    let number = known.last;
    let lasting = known.pictures.len() < ROOM;
    let cloth = block.filter(|block| tables().blocks[usize::from(*block)].id == banner::STANDING).map(|_| banner::POLE_QUADS);
    let picture = Arc::new(Picture { number, on_top, drawn, cloth, lasting });
    if lasting {
        known.numbers.insert(key, number);
        known.pictures.insert(number, picture);
    } else {
        known.passing.push_back((key, picture));
        if known.passing.len() > PASSING {
            known.passing.pop_front();
        }
    }
    Some(number)
}

/// What a camo applicator shows: `CamoApplicatorRenderer.extractArgument`.
#[derive(Debug)]
enum Window {
    Block(mod_api::BlockState),
    /// Something that can't go in a frame.
    Unknown,
}

impl Window {
    fn of(host: &dyn Host, stack: &ItemStack) -> Option<Self> {
        let camo = applicator::content(host, stack).camos.get(applicator::config(stack).slot)?.clone()?;
        Some(entity::camo_of(host, &camo)?.map_or(Self::Unknown, Self::Block))
    }

    fn drawn(&self) -> Option<Vec<item::Drawn>> {
        let (game, _) = game::game()?;
        Some(match self {
            Self::Block(state) => item::windows(&game.particle(game.number(*state))?, item::crumb_color(*state)),
            Self::Unknown => item::windows("framedblocks:block/camo_applicator_dummy", 0xFFFF_FFFF),
        })
    }
}

/// Only so that nobody has to guess how the item files say it.
#[cfg(test)]
mod tests {
    #[test]
    fn the_item_files_have_the_mark() {
        let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/framedblocks/items/framed_cube.json")).unwrap();
        assert!(file.contains(&super::MARK.to_string()) && file.contains(super::SOURCE));
    }
}
