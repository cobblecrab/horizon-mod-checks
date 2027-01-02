// What a new block does to the ones right beside it, as in the game itself: a fence joins, half a plant goes, a leaf looks
// again how far it is from its trunk. The game doesn't let a feature of a mod ask for that: `fnr_litho_shapes`.
use ::horizon_core::geometry::Direction;
use ::horizon_core::position::{BlockPos, ChunkPos};
use ::horizon_core::random::LegacyRandom;
use ::horizon_world::level::{Behaviours, BlockEntityNeighbors, LevelAccess, Ticks};
use ::horizon_world::registry::BlockStateId;
use ::mod_lithostitched::land::{At, Land};
use ::std::cell::RefCell;

/// The land as the game's rules want to see it. They only look.
struct Seen<'a, 'l> {
    land: RefCell<&'a mut (dyn Land + 'l)>,
    bottom: i32,
    top: i32,
    random: LegacyRandom,
}

impl BlockEntityNeighbors for Seen<'_, '_> {}

impl LevelAccess for Seen<'_, '_> {
    fn block_state(&self, at: BlockPos) -> BlockStateId {
        BlockStateId(self.land.borrow_mut().state([at.x, at.y, at.z]))
    }
    fn set_raw(&mut self, _: BlockPos, _: BlockStateId) -> Option<BlockStateId> {
        None
    }
    fn is_loaded(&self, _: BlockPos) -> bool {
        true
    }
    fn min_y(&self) -> i32 {
        self.bottom
    }
    fn max_y(&self) -> i32 {
        self.top
    }
    fn random(&mut self) -> &mut LegacyRandom {
        &mut self.random
    }
    fn game_time(&self) -> i64 {
        0
    }
    fn before_can_survive(&self, _: &Ticks, at: BlockPos, state: BlockStateId, survives: &mut Option<bool>) {
        crate::game::native_survival::can_survive_v2(state, [at.x, at.y, at.z], survives);
    }
    fn before_can_sustain_plant(&self, state: BlockStateId, ground: BlockStateId, at: BlockPos, may: &mut Option<bool>) {
        crate::game::native_survival::can_sustain_plant_v2(state, ground, [at.x, at.y, at.z], may);
    }
    fn before_may_place_on(&self, state: BlockStateId, ground: BlockStateId, at: BlockPos, may: &mut Option<bool>) {
        crate::game::native_survival::may_place_on_v2(state, ground, [at.x, at.y, at.z], may);
    }
    /// There's no light yet.
    fn sky_light(&self, _: BlockPos) -> i32 {
        0
    }
}

/// What has to happen a moment later: water that starts to flow, or a leaf that looks again.
pub struct Later {
    pub fluid: bool,
    /// Of the block or the fluid.
    pub name: String,
    pub at: At,
    pub delay: i32,
}

fn place(at: At) -> BlockPos {
    BlockPos::new(at[0], at[1], at[2])
}

/// `BlockState.updateShape`.
fn shape(
    rules: &Behaviours,
    land: &mut dyn Land,
    (state, at): (BlockStateId, At),
    side: Direction,
    (beside, there): (BlockStateId, At),
    later: &mut Vec<Later>,
) -> BlockStateId {
    let (bottom, top) = (land.bottom(), land.top());
    let mut seen = Seen { land: RefCell::new(land), bottom, top, random: LegacyRandom::new(0) };
    let mut ticks = Ticks::new(0);
    for x in -1..=1 {
        for z in -1..=1 {
            let _ = ticks.add_empty_chunk(ChunkPos::new((at[0] >> 4) + x, (at[2] >> 4) + z));
        }
    }
    let new = rules.update_shape(&mut seen, &mut ticks, state, place(at), side, place(there), beside);
    for (fluid, all) in [(false, &ticks.blocks), (true, &ticks.fluids)] {
        later.extend(all.all_queued().filter_map(|tick| {
            let name = if fluid {
                ::horizon_world::fluid::FluidKind::from_tick_id(tick.kind.0)?.name()
            } else {
                rules.table.name(rules.table.default_state(::horizon_world::level::BlockId(tick.kind.0 as u16)))
            };
            let at = [tick.pos.x, tick.pos.y, tick.pos.z];
            Some(Later { fluid, name: name.to_owned(), at, delay: tick.trigger_tick as i32 })
        }));
    }
    new
}

/// `StructureTemplate.updateShapeAtEdge` for one side of one block.
pub fn at_edge(rules: &Behaviours, land: &mut dyn Land, at: At, side: Direction) -> Vec<Later> {
    let mut later = Vec::new();
    let step = side.normal();
    let there: At = ::core::array::from_fn(|n| at[n] + step[n]);
    let (state, beside) = (BlockStateId(land.state(at)), BlockStateId(land.state(there)));
    let new = shape(rules, land, (state, at), side, (beside, there), &mut later);
    if new != state {
        land.set(at, new.0);
    }
    let new_beside = shape(rules, land, (beside, there), side.opposite(), (new, at), &mut later);
    if new_beside != beside {
        land.set(there, new_beside.0);
    }
    later
}

/// `Block.updateFromNeighbourShapes`, and the new block where it is.
pub fn look_around(rules: &Behaviours, land: &mut dyn Land, at: At) -> Vec<Later> {
    let mut later = Vec::new();
    let old = BlockStateId(land.state(at));
    let sides = [Direction::West, Direction::East, Direction::North, Direction::South, Direction::Down, Direction::Up];
    let new = sides.into_iter().fold(old, |state, side| {
        let step = side.normal();
        let there: At = ::core::array::from_fn(|n| at[n] + step[n]);
        let beside = BlockStateId(land.state(there));
        shape(rules, land, (state, at), side, (beside, there), &mut later)
    });
    if new != old {
        land.set(at, new.0);
    }
    later
}
