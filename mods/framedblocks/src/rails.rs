//! Rails: a framed slope with a rail on it stays wherever it is, and the powered ones pass their power on to every rail of their
//! kind. The original's `FramedPoweredRailSlopeBlock` and its sisters, and NeoForge's `PoweredRailBlock`: there a powered rail is
//! whatever is made like one, while Horizon only knows the very same block.
use crate::cut::Dir;
use crate::entity::{Placed, take_one};
use crate::tables::{Block, State, tables};
use crate::{carried, like};
use std::cell::Cell;

use mod_api::{
    BlockFace, BlockPart, BlockState, BlockUpdateFlags, Hand, HostBlockStates, ItemStack, LevelHost, LevelWriteHost, NeighborChangedV2Event,
    NeighbourUpdate, PlayerRef, RailFlexibleEvent, RailShape, RailValidShapeEvent, Registrar, ServerHost, SoundSource, SupportType,
};

const POWERED: [&str; 4] = [
    "minecraft:powered_rail",
    "framedblocks:framed_fancy_powered_rail",
    "framedblocks:framed_powered_rail_slope",
    "framedblocks:framed_fancy_powered_rail_slope",
];
const ACTIVATOR: [&str; 4] = [
    "minecraft:activator_rail",
    "framedblocks:framed_fancy_activator_rail",
    "framedblocks:framed_activator_rail_slope",
    "framedblocks:framed_fancy_activator_rail_slope",
];

thread_local! {
    /// The rail that was just told about its neighbour has done everything itself: the game's own rule for it is left out.
    static DONE: Cell<Option<BlockState>> = const { Cell::new(None) };
}

/// Whether the game's own rule for `state` is left out this time. Asked by the game right after `neighbor_changed_v2`.
pub fn done(state: impl FnOnce() -> Option<BlockState>) -> bool {
    DONE.get().is_some() && DONE.take() == state()
}

/// A framed slope with a rail on it, which carts go through.
pub fn is_slope(state: BlockState) -> bool {
    crate::states::number(state.block()).is_some_and(|number| tables().blocks[usize::from(number)].id.ends_with("rail_slope"))
}

/// The game's own rail that a framed one does the same to carts as, when that is more than carrying them.
pub fn like(state: BlockState) -> Option<&'static str> {
    let id = tables().blocks[usize::from(crate::states::number(state.block())?)].id;
    [&POWERED, &ACTIVATOR].into_iter().find(|line| line.contains(&id)).map(|line| line[0])
}

struct Rail {
    /// A slope never falls off.
    slope: bool,
    /// The rails it passes power on to.
    line: Option<&'static [&'static str; 4]>,
}

pub fn register(registrar: &mut dyn Registrar) {
    let line = |id: &str| [&POWERED, &ACTIVATOR].into_iter().find(|line| line.contains(&id));
    for block in tables().blocks.iter().filter(|block| block.id.ends_with("rail_slope") || line(block.id).is_some()) {
        let key = registrar.block_key(block.id);
        registrar.block_part(key, Rail { slope: block.id.ends_with("rail_slope"), line: line(block.id) });
    }
    for line in [&POWERED, &ACTIVATOR] {
        let key = registrar.block_key(line[0]);
        registrar.block_part(key, Rail { slope: false, line: Some(line) });
    }
}

fn add(at: [i32; 3], by: [i32; 3]) -> [i32; 3] {
    std::array::from_fn(|i| at[i] + by[i])
}

/// The step towards the high end of a rail that goes up, and whether the rail lies along x.
fn shape(host: &dyn LevelHost, state: BlockState) -> Option<(Option<[i32; 3]>, bool)> {
    Some(match host.state_property(state, "shape")? {
        "ascending_east" => (Some([1, 0, 0]), true),
        "ascending_west" => (Some([-1, 0, 0]), true),
        "ascending_north" => (Some([0, 0, -1]), false),
        "ascending_south" => (Some([0, 0, 1]), false),
        "east_west" => (None, true),
        _ => (None, false),
    })
}

/// `findPoweredRailSignal`: whether a rail further on, up to eight away, gets power.
fn power(host: &dyn LevelWriteHost, line: &[&str; 4], at: [i32; 3], state: BlockState, forward: bool, depth: u8) -> bool {
    if depth >= 8 {
        return false;
    }
    let Some((up, along_x)) = shape(host, state) else { return false };
    let step = match (along_x, forward) {
        (true, true) => [-1, 0, 0],
        (true, false) => [1, 0, 0],
        (false, true) => [0, 0, 1],
        (false, false) => [0, 0, -1],
    };
    let mut next = add(at, step);
    let climbs = up == Some(step);
    if climbs {
        next[1] += 1;
    }
    same(host, line, next, forward, depth, along_x) || (!climbs && same(host, line, add(next, [0, -1, 0]), forward, depth, along_x))
}

/// `isSameRailWithPower`.
fn same(host: &dyn LevelWriteHost, line: &[&str; 4], at: [i32; 3], forward: bool, depth: u8, along_x: bool) -> bool {
    let Some(state) = host.block_state(at) else { return false };
    host.state_block(state).is_some_and(|id| line.contains(&id))
        && shape(host, state).is_some_and(|(_, lies)| lies == along_x)
        && host.state_property(state, "powered") == Some("true")
        && (host.has_neighbor_signal(at) || power(host, line, at, state, forward, depth + 1))
}

#[mod_api::horizon_part]
impl BlockPart for Rail {
    fn neighbor_changed_v2(&self, host: &mut dyn LevelWriteHost, event: &mut NeighborChangedV2Event) {
        DONE.set(None);
        let (at, state) = ([event.pos.x, event.pos.y, event.pos.z], event.state);
        if host.block_state(at) != Some(state) {
            return;
        }
        if !self.slope {
            // The game drops it when what it lies on is gone.
            let Some((up, _)) = shape(host, state) else { return };
            let holds = |by: [i32; 3]| host.face_sturdy(add(at, by), BlockFace::Up, SupportType::Rigid) == Some(true);
            if !holds([0, -1, 0]) || up.is_some_and(|side| !holds(side)) {
                return;
            }
        }
        if let Some(line) = self.line {
            let was = host.state_property(state, "powered") == Some("true");
            let is = host.has_neighbor_signal(at) || power(host, line, at, state, true, 0) || power(host, line, at, state, false, 0);
            if is != was
                && let Ok(changed) = state.with(&host.block_states(), "powered", if is { "true" } else { "false" })
            {
                host.set_block(at, changed, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
                host.update_neighbors(add(at, [0, -1, 0]), state, NeighbourUpdate::Neighbours);
                if shape(host, state).is_some_and(|(up, _)| up.is_some()) {
                    host.update_neighbors(add(at, [0, 1, 0]), state, NeighbourUpdate::Neighbours);
                }
                return;
            }
        }
        DONE.set(Some(state));
    }

    /// The plain slope is a straight rail in the original.
    fn rail_flexible(&self, _: &dyn LevelHost, event: &mut RailFlexibleEvent) {
        event.flexible &= !self.slope;
    }

    /// A slope stays a slope: only the way it goes up changes with the rails beside it.
    fn rail_valid_shape(&self, _: &dyn LevelHost, event: &mut RailValidShapeEvent) {
        use RailShape::{AscendingEast, AscendingNorth, AscendingSouth, AscendingWest};
        event.valid &= !self.slope || matches!(event.shape, AscendingEast | AscendingNorth | AscendingSouth | AscendingWest);
    }
}

/// The rails that can be laid on a framed slope, and what it becomes.
const ON_SLOPE: [(&str, &str); 8] = [
    ("minecraft:rail", "framedblocks:framed_rail_slope"),
    ("minecraft:powered_rail", "framedblocks:framed_powered_rail_slope"),
    ("minecraft:detector_rail", "framedblocks:framed_detector_rail_slope"),
    ("minecraft:activator_rail", "framedblocks:framed_activator_rail_slope"),
    ("framedblocks:framed_fancy_rail", "framedblocks:framed_fancy_rail_slope"),
    ("framedblocks:framed_fancy_powered_rail", "framedblocks:framed_fancy_powered_rail_slope"),
    ("framedblocks:framed_fancy_detector_rail", "framedblocks:framed_fancy_detector_rail_slope"),
    ("framedblocks:framed_fancy_activator_rail", "framedblocks:framed_fancy_activator_rail_slope"),
];

/// `FramedSlopeBlock.useItemOn`: what a slope with its low side down becomes when a rail is laid on its top or its slanted side.
pub fn laid(block: &Block, own: State, face: [i32; 3], item: &str) -> Option<(&'static str, State)> {
    let (_, to) = ON_SLOPE.iter().find(|(rail, _)| *rail == item)?;
    if block.id != "framedblocks:framed_slope" || block.get(own, "type") != Some("bottom") {
        return None;
    }
    let facing = block.get(own, "facing")?;
    let slanted = Dir::ALL.into_iter().find(|dir| dir.name() == facing)?.opposite();
    if ![Dir::Up, slanted].iter().any(|side| side.normal() == face) {
        return None;
    }
    let made = tables().block(to)?;
    let state = made.with(made.default_state(), "shape", &format!("ascending_{facing}"));
    Some((made.id, made.with(state, "waterlogged", block.get(own, "waterlogged").unwrap_or("false"))))
}

/// Lays it there.
pub fn lay(host: &mut dyn ServerHost, placed: &mut Placed, player: PlayerRef, hand: Hand, stack: &ItemStack, (id, own): (&str, State)) {
    placed.become_other(host, id, own);
    take_one(host, player, hand, stack);
    let sounds_as = if placed.block.double() {
        // The rail of a fancy one is a frame too.
        let camo = carried::camos(host, stack).into_iter().next().flatten();
        let state = camo.as_ref().map(|camo| camo.state);
        if camo.is_some() {
            placed.change(host, |frame| frame.camos[1] = camo);
        }
        state
    } else {
        host.block_key("minecraft:rail").and_then(|rail| host.block_state_default(rail))
    };
    if let Some((sound, volume, pitch)) = like::put_down(&host.block_states(), sounds_as) {
        let middle = placed.pos.map(|at| f64::from(at) + 0.5);
        placed.level.play_sound_except(host, &sound, middle, SoundSource::Blocks, volume, pitch, None);
    }
}
