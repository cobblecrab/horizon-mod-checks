//! `MetalFence` and `MetalFenceMiddle`: fences that become one tall fence when you stack them.
use crate::facing;
use mod_api::{
    BlockFace, BlockKey, BlockPart, BlockState, Direction, Host, Identifier, IsPathfindableEvent, LevelHost, LevelTicksHost, MirrorEvent, RotateEvent,
    StateCollision, StateForPlacementEvent, SupportType, UpdateShapeEvent, WorldgenHost,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use std::time::Instant;

type Pos = [i32; 3];

/// Each side, with the place beside it and the side of what stands there.
const SIDES: [(&str, Pos, BlockFace); 4] = [
    ("north", [0, 0, -1], BlockFace::South),
    ("south", [0, 0, 1], BlockFace::North),
    ("east", [1, 0, 0], BlockFace::West),
    ("west", [-1, 0, 0], BlockFace::East),
];

/// `Block.isExceptionForConnection`: whole blocks that no fence joins. Leaves are too, but those have no sturdy side anyway.
const NEVER: [&str; 5] = ["minecraft:barrier", "minecraft:carved_pumpkin", "minecraft:jack_o_lantern", "minecraft:melon", "minecraft:pumpkin"];

/// What the tags say of a block, as far as `canConnect` asks.
#[derive(Clone, Copy, Default)]
struct Groups {
    fence: bool,
    wooden: bool,
    shulker: bool,
}

/// The answers of the tags, kept until they change: Horizon goes through all tags of the game for each one, and a wall of these
/// fences asks very often. Asked from the block's side, because `block_in_tag` knows no tags at all for players far from the
/// others (Horizon fbf1ec3).
#[derive(Clone)]
pub struct Tagged(Arc<Asked>);

struct Asked {
    known: RwLock<Known>,
    begin: Instant,
    /// The seconds since then, as of the last tick. Reading the clock at each question would cost more than the answer.
    now: AtomicU64,
}

#[derive(Default)]
struct Known {
    /// In which second the tags changed last.
    changed: u64,
    /// The second it was asked in, and the answer.
    blocks: HashMap<BlockKey, (u64, Groups)>,
}

/// With regions on, one that is in the middle of its tick still has the old tags while the server's game has the new ones. So an answer
/// from the first seconds after a change counts only for the second it was asked in, and an old one can't stay.
const UNSURE: u64 = 10;

fn still_counts(changed: u64, asked: u64, now: u64) -> bool {
    asked > changed + UNSURE || asked == now
}

impl Default for Tagged {
    fn default() -> Self {
        Self(Arc::new(Asked { known: RwLock::default(), begin: Instant::now(), now: AtomicU64::new(0) }))
    }
}

impl Tagged {
    /// Once in every tick of a world.
    pub fn look_at_the_clock(&self) {
        self.0.now.store(self.0.begin.elapsed().as_secs(), Ordering::Relaxed);
    }

    pub fn forget(&self) {
        self.look_at_the_clock();
        let changed = self.0.now.load(Ordering::Relaxed);
        *self.0.known.write().unwrap_or_else(PoisonError::into_inner) = Known { changed, blocks: HashMap::new() };
    }

    fn of(&self, level: &dyn LevelHost, block: BlockKey) -> Groups {
        let now = self.0.now.load(Ordering::Relaxed);
        let known = self.0.known.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(&(asked, groups)) = known.blocks.get(&block)
            && still_counts(known.changed, asked, now)
        {
            return groups;
        }
        drop(known);
        let tags = level.tags();
        let Some(all) = tags.block_tags(block) else { return Groups::default() };
        let is_in = |tag| Identifier::parse(tag).ok().and_then(|tag| tags.key(&tag)).is_some_and(|tag| all.contains(&tag));
        let found = Groups { fence: is_in("minecraft:fences"), wooden: is_in("minecraft:wooden_fences"), shulker: is_in("minecraft:shulker_boxes") };
        self.0.known.write().unwrap_or_else(PoisonError::into_inner).blocks.insert(block, (now, found));
        found
    }
}

fn beside(pos: Pos, by: Pos) -> Pos {
    [pos[0] + by[0], pos[1] + by[1], pos[2] + by[2]]
}

pub struct Metal {
    pub block: BlockKey,
    /// Whether the middle of a tall one has a part of its own.
    pub middle: bool,
    pub gates: Arc<OnceLock<Vec<BlockKey>>>,
    pub tagged: Tagged,
    pub states: OnceLock<States>,
}

/// What Java asks with `instanceof`: a fence, a wall, or a gate, of the game or of any mod. Horizon doesn't tell a mod what a
/// block is made like, but each of these has properties that no other block has together. Only iron bars and panes have those of
/// a fence, and nobody can jump over a fence.
fn is_fence_wall_or_gate(level: &dyn LevelHost, state: BlockState) -> bool {
    let says = |name| level.state_property(state, name);
    if says("in_wall").is_some() {
        return says("open").is_some() && says("facing").is_some();
    }
    match says("north") {
        Some("none" | "low" | "tall") => says("up").is_some() && says("waterlogged").is_some(),
        Some("true" | "false") => {
            says("waterlogged").is_some() && says("up").is_none() && says("fencepart").is_none()
                && matches!(level.block_states().collision(state), Some(StateCollision::Fixed(boxes)) if boxes.iter().any(|one| one[4] > 1.0))
        }
        _ => false,
    }
}

impl Metal {
    /// `canConnect`.
    fn joins(&self, level: &dyn LevelHost, pos: Pos, state: BlockState, its_side: BlockFace) -> bool {
        let block = state.block();
        let is_in = self.tagged.of(level, block);
        if is_in.fence && is_in.wooden == self.tagged.of(level, self.block).wooden {
            return true;
        }
        if self.gates.get().is_some_and(|all| all.contains(&block)) || is_fence_wall_or_gate(level, state) {
            return true;
        }
        level.face_sturdy(pos, its_side, SupportType::Full) == Some(true)
            && !level.state_block(state).is_none_or(|name| NEVER.contains(&name))
            && !is_in.shulker
    }

    fn states(&self, level: &dyn LevelHost) -> Option<&States> {
        if self.states.get().is_none() {
            let _ = self.states.set(States::new(level, self.block)?);
        }
        self.states.get()
    }

    /// `getConnectionStatus`: which part of a tall one it is, as in PARTS.
    fn part(&self, level: &dyn LevelHost, pos: Pos) -> usize {
        let same = |by| level.block_state(beside(pos, by)).is_some_and(|state| state.block() == self.block);
        match same([0, 1, 0]) {
            false => 0,
            true if self.middle && same([0, -1, 0]) => 1,
            true => 2,
        }
    }
}

/// What one state of a metal fence becomes. Asking the game for another state costs more than all else, and a wall of these fences does so
/// at every block that is put beside it.
struct Next {
    /// For each of SIDES: not joined, and joined.
    sides: [[BlockState; 2]; 4],
    /// The top, middle and bottom. Not all of these fences have a middle.
    parts: [Option<BlockState>; 3],
}

/// All states of one metal fence, worked out once in a game.
pub struct States {
    first: u16,
    all: Vec<Next>,
}

const PARTS: [&str; 3] = ["top", "middle", "bottom"];

impl States {
    fn new(level: &dyn LevelHost, block: BlockKey) -> Option<Self> {
        let states = level.block_states();
        let all = states.states_of(block)?;
        let next = |state: BlockState| {
            let mut sides = [[state; 2]; 4];
            for ((name, ..), both) in SIDES.iter().zip(&mut sides) {
                *both = [state.with(&states, name, "false").ok()?, state.with(&states, name, "true").ok()?];
            }
            Some(Next { sides, parts: PARTS.map(|part| state.with(&states, "fencepart", part).ok()) })
        };
        Some(Self { first: all.first().ordinal(), all: all.iter().map(next).collect::<Option<_>>()? })
    }

    fn next(&self, state: BlockState) -> Option<&Next> {
        self.all.get(usize::from(state.ordinal().checked_sub(self.first)?))
    }
}

#[mod_api::horizon_part]
impl BlockPart for Metal {
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let pos = [event.context.pos.x, event.context.pos.y, event.context.pos.z];
        let states = self.states(level)?;
        let mut state = event.state;
        for (n, (_, by, its_side)) in SIDES.into_iter().enumerate() {
            let there = beside(pos, by);
            let joins = level.block_state(there).is_some_and(|other| self.joins(level, there, other, its_side));
            state = states.next(state)?.sides[n][usize::from(joins)];
        }
        states.next(state)?.parts[self.part(level, pos)].map(Some)
    }

    fn update_shape(&self, level: &mut dyn LevelTicksHost, event: &mut UpdateShapeEvent) -> Option<BlockState> {
        let there = [event.neighbour_pos.x, event.neighbour_pos.y, event.neighbour_pos.z];
        let states = self.states(&*level)?;
        let mut state = event.state;
        let side = match event.direction {
            Direction::North => Some(0),
            Direction::South => Some(1),
            Direction::East => Some(2),
            Direction::West => Some(3),
            _ => None,
        };
        if let Some(side) = side {
            let joins = self.joins(&*level, there, event.neighbour, SIDES[side].2);
            state = states.next(state)?.sides[side][usize::from(joins)];
        }
        let part = self.part(&*level, [event.pos.x, event.pos.y, event.pos.z]);
        states.next(state)?.parts[part]
    }

    fn is_pathfindable(&self, _: &dyn Host, event: &mut IsPathfindableEvent) {
        event.pathfindable = false;
    }

    /// A structure doesn't turn it along: the original forgot, and what stands beside it puts it right again.
    fn rotate(&self, _: &dyn WorldgenHost, event: &mut RotateEvent<'_>) {
        *event.rotated = event.state;
    }

    fn mirror(&self, _: &dyn WorldgenHost, event: &mut MirrorEvent<'_>) {
        facing::mirror(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_from_just_after_a_change_of_the_tags_does_not_stay() {
        assert!(still_counts(100, 103, 103));
        assert!(!still_counts(100, 103, 104), "a region may still have had the old tags");
        assert!(!still_counts(100, 99, 700), "asked just before the change, written down just after it");
        assert!(still_counts(100, 111, 700));
    }
}
