//! A slab put on a slab makes one block of both, and so do two panels, the layers of a layered cube and the boards on the sides of one
//! place: the original's `FramedSpecialBlockItem`. The game asks a mod nowhere whether something may be put into a block that is there
//! already, so the item answers the click before the game puts anything down.
use crate::cut::Dir;
use crate::{blueprint, carried};
use crate::entity::{Placed, block_of, take_one};
use crate::like;
use crate::place::At;
use crate::states;
use crate::tables::{Block, State, tables};

use mod_api::{
    BlockKey, BlockState, BlockUpdateFlags, Host, HostBlockStates, HostSide, InteractionResult, ItemStack, LevelRef, PlayerRef, ServerHost,
    SoundSource, UseOnEvent,
};

pub struct Whole {
    pub pos: [i32; 3],
    /// What there is then.
    pub state: BlockState,
    /// What was inside goes in the second half.
    second: bool,
}

const TOGETHER: [&str; 4] =
    ["framedblocks:framed_slab", "framedblocks:framed_panel", "framedblocks:framed_layered_cube", "framedblocks:framed_board"];

/// `holds`: the item has camos, or at least a list of them. `chosen`: the player chose how the block will stand.
pub fn fits(block: &Block, own: State, at: &At, clicked: bool, holds: bool, chosen: bool) -> bool {
    if chosen && (clicked && block.id != "framedblocks:framed_board" || block.id == "framedblocks:framed_layered_cube") {
        return false;
    }
    match block.id {
        "framedblocks:framed_slab" => {
            let free = if block.is(own, "top") { Dir::Down } else { Dir::Up };
            !at.sneaks && (!clicked || at.side == free || at.along(free) > 0.5)
        }
        "framedblocks:framed_panel" => {
            let free = block.get(own, "facing").map_or(Dir::North, crate::place::dir).opposite();
            !at.sneaks && (!clicked || at.side == free || at.along(free) > 0.5)
        }
        "framedblocks:framed_layered_cube" => {
            let whole = block.get(own, "layers") == Some("8");
            !whole && !holds && !at.sneaks && (!clicked || block.get(own, "facing") == Some(at.side.name()))
        }
        "framedblocks:framed_board" => {
            let depth = at.along(at.side);
            !holds && !at.sneaks && (!clicked || faces(block, own) & bit(at.side) == 0 || depth > 0.0 && depth < 3.0 / 32.0)
        }
        _ => false,
    }
}

fn faces(block: &Block, own: State) -> u8 {
    block.get(own, "faces").and_then(|faces| faces.parse().ok()).unwrap_or(0)
}

fn bit(side: Dir) -> u8 {
    1 << side as u8
}

/// `getReplacementState`: the block and its state, and whether what was inside goes in the second half.
pub fn made(block: &'static Block, own: State, at: &At, clicked: bool) -> Option<(&'static str, State, bool)> {
    let double = |id: &'static str| Some((id, tables().block(id)?));
    match block.id {
        "framedblocks:framed_slab" => {
            let (id, new) = double("framedblocks:framed_double_slab")?;
            Some((id, new.default_state(), block.is(own, "top")))
        }
        "framedblocks:framed_panel" => {
            let (id, new) = double("framedblocks:framed_double_panel")?;
            Some((id, new.with(new.default_state(), "facing", block.get(own, "facing")?), false))
        }
        "framedblocks:framed_layered_cube" => {
            let layers: u8 = block.get(own, "layers")?.parse().ok()?;
            Some((block.id, block.with(own, "layers", &(layers + 1).min(8).to_string()), false))
        }
        _ => {
            let mut side = at.side.opposite();
            if clicked {
                side = if at.in_middle(side, 2.0 / 16.0) { side.opposite() } else { at.nearest_edge(side) };
            }
            let faces = faces(block, own);
            (faces & bit(side) == 0).then(|| (block.id, block.with(own, "faces", &(faces | bit(side)).to_string()), false))
        }
    }
}

/// A click with a block's item.
pub struct Click {
    pub item: BlockKey,
    pub pos: [i32; 3],
    pub face: [i32; 3],
    pub point: [f64; 3],
}

/// Whether the held item goes into a block that is there already, and what comes of it. `Some(None)`: it would, but that side is
/// taken, and then nothing is put down.
pub fn into(host: &dyn Host, level: LevelRef, player: PlayerRef, click: &Click, chosen: Option<State>, holds: bool) -> Option<Option<Whole>> {
    let side = Dir::ALL.into_iter().find(|side| side.normal() == click.face)?;
    let find = |pos: [i32; 3]| {
        let state = level.block_state(host, pos).filter(|state| state.block() == click.item)?;
        block_of(host, state)
    };
    let mut at = At {
        around: None,
        pos: click.pos,
        side,
        hit: click.point,
        yaw: 0.0,
        looks: Dir::North,
        sneaks: player.entity().is_shift_key_down(host).unwrap_or(false),
        water: false,
        replaces: false,
    };
    let fits = |block: &Block, own, at: &At, clicked| fits(block, own, at, clicked, holds, chosen.is_some());
    let clicked = find(click.pos).filter(|(block, own)| fits(block, *own, &at, true));
    let ((block, own), clicked) = match clicked {
        Some(there) => (there, true),
        None => {
            // A block that anything can go into, such as grass, is what the item would take the place of itself.
            let state = level.block_state(host, click.pos)?;
            if host.block_states().replaceable(state) == Some(true) {
                return None;
            }
            at.pos = std::array::from_fn(|i| click.pos[i] + click.face[i]);
            (find(at.pos).filter(|(block, own)| fits(block, *own, &at, false))?, false)
        }
    };
    let to = match chosen {
        None => made(block, own, &at, clicked),
        Some(chosen) if block.id == "framedblocks:framed_board" => {
            let both = faces(block, own) | faces(block, chosen);
            // With nothing to add, the original puts the chosen board down as if this one weren't there: its camo and its other sides
            // are gone. Here nothing happens (`PORT.md`, B87).
            (both != faces(block, own)).then(|| (block.id, block.with(own, "faces", &both.to_string()), false))
        }
        Some(_) => None,
    };
    let whole = to.and_then(|(id, own, second)| {
        let state = states::made(&host.block_states(), tables().number(id)?, own)?;
        Some(Whole { pos: at.pos, state, second })
    });
    Some(whole)
}

fn put(host: &mut dyn ServerHost, level: LevelRef, player: PlayerRef, stack: &ItemStack, event: &UseOnEvent<'_>, into: &Whole) {
    let mut frame = Placed::at(host, level, into.pos).map(|placed| placed.frame).unwrap_or_default();
    if level.set_block(host, into.pos, into.state, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS).is_err() {
        return;
    }
    let camos = carried::camos(host, stack);
    if into.second {
        frame.camos.swap(0, 1);
    }
    let mut camo = None;
    if let Some(mut placed) = Placed::at(host, level, into.pos) {
        // The half that is new gets what is in the item.
        if placed.block.double()
            && let Some(first) = camos.into_iter().next()
        {
            camo = first.as_ref().map(|camo| camo.state);
            frame.camos[usize::from(!into.second)] = first;
        }
        placed.change(host, |new| *new = frame);
    }
    if !player.is_creative(host).unwrap_or(false) {
        take_one(host, player, event.hand, stack);
    }
    if let Some((sound, volume, pitch)) = like::put_down(&host.block_states(), camo) {
        let middle = into.pos.map(|at| f64::from(at) + 0.5);
        level.play_sound_except(host, &sound, middle, SoundSource::Blocks, volume, pitch, None);
    }
}

/// Whether two of these can be in one place.
pub fn goes_together(number: u16) -> bool {
    TOGETHER.contains(&tables().blocks[usize::from(number)].id)
}

/// A click with one of the four items on such a block. `None`: the game puts the block down as any other.
pub fn click(host: HostSide, event: &UseOnEvent<'_>, chosen: Option<State>) -> Option<InteractionResult> {
    let reads: &dyn Host = match &host {
        HostSide::Client(host) => &**host,
        HostSide::Server(host) => &**host,
    };
    let item = reads.item_block(event.stack.item())?;
    if !goes_together(states::number(item)?) {
        return None;
    }
    let player = reads.player(event.player)?;
    if player.may_build(reads) == Some(false) || blueprint::is_pasting() {
        return None;
    }
    let level = player.entity().level(reads)?;
    let holds = !carried::camos(reads, event.stack).is_empty();
    let clicked = Click { item, pos: event.pos, face: event.face, point: event.hit.point };
    let Some(into) = into(reads, level, player, &clicked, chosen, holds)? else { return Some(InteractionResult::Fail) };
    let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
    put(host, level, player, event.stack, event, &into);
    // In single player nobody else swings the arm.
    Some(if player.is_singleplayer_owner(host) { InteractionResult::SuccessServer } else { InteractionResult::Success })
}
