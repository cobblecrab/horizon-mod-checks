//! `GarageDoor`: a rail with a door that rolls down until the ground, and up again.
//!
//! Only the top row is there when it's open. A click or redstone closes a column: from below its top down, everything that is
//! air becomes door. Then the next column of the same door follows.
use crate::facing;
use mod_api::{
    BlockKey, BlockPart, BlockState, BlockUpdateFlags, Direction, Host, HostBlockStates, InteractionResult, IsPathfindableEvent, ItemKey, ItemStack, LevelHost, LevelRef,
    LevelWriteHost, MirrorEvent, NeighborChangedV2Event, OnDestroyedByPlayerEvent, RandomSource, RotateEvent, ServerHost, SoundSource,
    StateForPlacementEvent, UseItemOnEvent, WorldgenHost,
};
use std::sync::OnceLock;

const SOUND: &str = "mcwdoors:block.garage";
/// `Direction.Plane.HORIZONTAL`, in Java's order: north, east, south, west.
const AROUND: [[i32; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];
/// `SignalGetter.DIRECTIONS`: all six sides, in Java's order.
const AROUND_ALL: [([i32; 3], Direction); 6] = [
    ([0, -1, 0], Direction::Down),
    ([0, 1, 0], Direction::Up),
    ([0, 0, -1], Direction::North),
    ([0, 0, 1], Direction::South),
    ([-1, 0, 0], Direction::West),
    ([1, 0, 0], Direction::East),
];

type Pos = [i32; 3];

fn up(pos: Pos) -> Pos {
    [pos[0], pos[1] + 1, pos[2]]
}
fn down(pos: Pos) -> Pos {
    [pos[0], pos[1] - 1, pos[2]]
}

/// A garage door block that stands somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece<S> {
    state: S,
    open: bool,
}

/// The world as a garage door sees it.
trait World {
    type State: Copy;
    /// The garage door of this kind that stands here.
    fn piece(&self, pos: Pos) -> Option<Piece<Self::State>>;
    fn is_air(&self, pos: Pos) -> bool;
    fn lowest(&self) -> i32;
    /// Changes `open` of a piece.
    fn set_open(&mut self, pos: Pos, piece: Self::State, open: bool);
    /// Puts a closed middle piece that looks the way `like` does.
    fn put_middle(&mut self, pos: Pos, like: Self::State);
    fn take(&mut self, pos: Pos);
}

/// `toggleDoor`: opens or closes the column of `clicked`, looking the way `like` does, and then those beside it.
fn toggle<W: World>(world: &mut W, clicked: Pos, open: bool, like: W::State) {
    let mut top = clicked;
    while world.piece(up(top)).is_some() {
        top = up(top);
    }
    let Some(piece) = world.piece(top) else { return };
    world.set_open(top, piece.state, open);
    let mut at = down(top);
    if open {
        while world.piece(at).is_some() {
            world.take(at);
            at = down(at);
        }
    } else {
        // The original never stops below the world, where everything is air, and the game hangs (B14, PORT.md).
        while at[1] >= world.lowest() && world.is_air(at) {
            world.put_middle(at, like);
            at = down(at);
        }
    }
    for [x, z] in AROUND {
        let beside = [top[0] + x, top[1], top[2] + z];
        if let Some(piece) = world.piece(beside)
            && piece.open != open
        {
            toggle(world, beside, open, piece.state);
        }
    }
}

fn both() -> BlockUpdateFlags {
    BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS
}

/// While a player's click is handled.
struct Clicked<'a> {
    host: &'a mut dyn ServerHost,
    level: LevelRef,
    block: BlockKey,
    lowest: i32,
}

impl World for Clicked<'_> {
    type State = BlockState;
    fn piece(&self, pos: Pos) -> Option<Piece<BlockState>> {
        let state = self.level.block_state(&*self.host, pos)?;
        if state.block() != self.block {
            return None;
        }
        Some(Piece { state, open: state.property(&self.host.block_states(), "open").ok().flatten() == Some("true") })
    }
    fn is_air(&self, pos: Pos) -> bool {
        self.level.block_state(&*self.host, pos).and_then(|state| self.host.block_states().is_air(state)) == Some(true)
    }
    fn lowest(&self) -> i32 {
        self.lowest
    }
    fn set_open(&mut self, pos: Pos, piece: BlockState, open: bool) {
        let state = piece.with(&self.host.block_states(), "open", if open { "true" } else { "false" });
        if let Ok(state) = state {
            let _ = self.level.set_block(self.host, pos, state, both());
        }
    }
    fn put_middle(&mut self, pos: Pos, like: BlockState) {
        let states = self.host.block_states();
        let middle = like.with(&states, "part", "middle").and_then(|state| state.with(&states, "open", "false"));
        if let Ok(state) = middle.and_then(|state| state.with(&states, "powered", "false")) {
            let _ = self.level.set_block(self.host, pos, state, both());
        }
    }
    fn take(&mut self, pos: Pos) {
        if let Some(air) = self.host.block_state_id("minecraft:air") {
            let _ = self.level.set_block(self.host, pos, air, both());
        }
    }
}

/// What a state of a garage door is, and what it becomes.
struct Look {
    open: bool,
    powered: bool,
    /// The same with `open` false and true.
    opened: [BlockState; 2],
    /// The same with `powered` false and true.
    power: [BlockState; 2],
    /// The closed middle piece that goes with it.
    middle: BlockState,
}

/// All states of one garage door, worked out once in a game. Asking the game for each piece again cost as much as all else together
/// with a thousand doors that roll all the time.
pub struct Known {
    first: u16,
    looks: Vec<Look>,
    air: BlockState,
}

impl Known {
    fn new(level: &dyn LevelWriteHost, block: BlockKey) -> Option<Self> {
        let states = level.block_states();
        let all = states.states_of(block)?;
        let is = |state: BlockState, name| Some(state.property(&states, name).ok()?? == "true");
        let both = |state: BlockState, name| Some([state.with(&states, name, "false").ok()?, state.with(&states, name, "true").ok()?]);
        let look = |state: BlockState| {
            let closed = state.with(&states, "part", "middle").ok()?.with(&states, "open", "false").ok()?;
            Some(Look {
                open: is(state, "open")?,
                powered: is(state, "powered")?,
                opened: both(state, "open")?,
                power: both(state, "powered")?,
                middle: closed.with(&states, "powered", "false").ok()?,
            })
        };
        Some(Self { first: all.first().ordinal(), looks: all.iter().map(look).collect::<Option<_>>()?, air: level.block_state_id("minecraft:air")? })
    }
    fn look(&self, state: BlockState) -> Option<&Look> {
        self.looks.get(usize::from(state.ordinal().checked_sub(self.first)?))
    }
}

/// While the game tells a block that something beside it changed.
struct Told<'a> {
    level: &'a mut dyn LevelWriteHost,
    block: BlockKey,
    known: &'a Known,
}

impl Told<'_> {
    /// `level.hasNeighborSignal(pos) || level.hasNeighborSignal(pos.below())` for a piece at `pos`. Air and garage doors never give a
    /// signal, and most of what is around a door is one of these.
    fn has_signal(&self, pos: Pos) -> bool {
        [pos, down(pos)].into_iter().any(|middle| {
            AROUND_ALL.into_iter().any(|([x, y, z], side)| {
                let at = [middle[0] + x, middle[1] + y, middle[2] + z];
                let quiet = at == pos || self.level.block_state(at).is_none_or(|state| state == self.known.air || state.block() == self.block);
                !quiet && self.level.signal(at, side) > 0
            })
        })
    }
}

impl World for Told<'_> {
    type State = BlockState;
    fn piece(&self, pos: Pos) -> Option<Piece<BlockState>> {
        let state = self.level.block_state(pos).filter(|state| state.block() == self.block)?;
        Some(Piece { state, open: self.known.look(state)?.open })
    }
    fn is_air(&self, pos: Pos) -> bool {
        self.level.block_state(pos).and_then(|state| self.level.block_states().is_air(state)) == Some(true)
    }
    fn lowest(&self) -> i32 {
        self.level.min_y()
    }
    fn set_open(&mut self, pos: Pos, piece: BlockState, open: bool) {
        if let Some(look) = self.known.look(piece) {
            self.level.set_block(pos, look.opened[usize::from(open)], both());
        }
    }
    fn put_middle(&mut self, pos: Pos, like: BlockState) {
        if let Some(look) = self.known.look(like) {
            self.level.set_block(pos, look.middle, both());
        }
    }
    fn take(&mut self, pos: Pos) {
        self.level.set_block(pos, self.known.air, both());
    }
}

pub struct Garage {
    pub block: BlockKey,
    pub item: ItemKey,
    pub known: OnceLock<Known>,
}

#[mod_api::horizon_part]
impl BlockPart for Garage {
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        facing::placed(level, event).map(Some)
    }

    fn rotate(&self, context: &dyn WorldgenHost, event: &mut RotateEvent<'_>) {
        facing::rotate(context, event);
    }

    fn mirror(&self, _: &dyn WorldgenHost, event: &mut MirrorEvent<'_>) {
        facing::mirror(event);
    }

    fn is_pathfindable(&self, _: &dyn Host, event: &mut IsPathfindableEvent) {
        event.pathfindable = false;
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        if click.stack.is_some_and(|stack| stack.item() == self.item) {
            return Some(InteractionResult::Pass);
        }
        let level = host.player(click.player)?.entity().level(host)?;
        let lowest = level.dimension_shape(host)?.min_y;
        let open = event.state.property(&host.block_states(), "open").ok().flatten() == Some("true");
        toggle(&mut Clicked { host, level, block: self.block, lowest }, click.pos, !open, event.state);
        let pitch = level.with_random(host, |random| random.next_float())? * 0.1 + 0.8;
        level.play_sound(host, SOUND, click.pos.map(|at| f64::from(at) + 0.5), SoundSource::Blocks, 0.5, pitch);
        Some(InteractionResult::Success)
    }

    fn neighbor_changed_v2(&self, level: &mut dyn LevelWriteHost, event: &mut NeighborChangedV2Event) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let known = match self.known.get() {
            Some(known) => known,
            None => {
                let Some(known) = Known::new(level, self.block) else { return };
                self.known.get_or_init(|| known)
            }
        };
        let Some(look) = known.look(event.state) else { return };
        let mut world = Told { level, block: self.block, known };
        let powered = world.has_signal(pos);
        if look.powered == powered {
            return;
        }
        toggle(&mut world, pos, powered, event.state);
        // The original puts the piece back that the door just rolled up, and it stays behind in the air (B15, PORT.md).
        if world.piece(pos).is_none() {
            return;
        }
        level.set_block(pos, look.power[usize::from(powered)], both());
    }

    /// `playerWillDestroy`: the top gives the door back, whatever it's broken with. The original has no loot table.
    fn on_destroyed_by_player(&self, host: &mut dyn ServerHost, event: &mut OnDestroyedByPlayerEvent<'_>) -> Option<bool> {
        let player = host.player(event.player)?;
        let is_top = event.state.property(&host.block_states(), "part").ok().flatten() == Some("top");
        if is_top && player.is_creative(host) == Some(false) {
            let level = player.entity().level(host)?;
            let _ = level.pop_resource(host, event.pos, ItemStack::of(self.item));
        }
        None
    }
}

#[cfg(test)]
mod tests;
