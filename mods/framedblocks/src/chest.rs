//! The chest and the secret storage: how they open and close, and the lid of a chest that moves. Horizon keeps what is in them and shows
//! it; `src/game/chest.rs` and `src/game/chest_slots.rs` make two chests one.
use crate::cut::{Dir, Op};
use crate::draw::{item, store};
use crate::entity::block_of;
use crate::tables::{Block, Cut, Picture, State, tables};
use crate::{moving, states};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard};

use mod_api::{
    BlockEntityPart, BlockEntityRenderBoundingBoxEvent, BlockEntitySubmitEvent, BlockState, BlockUpdateFlags, ClientHost, HostBlockStates as _, LevelRef,
    ModContainer, PlayerRef, Registrar, ServerHost, SoundSource, StatType,
};

pub const CHEST: &str = "framedblocks:framed_chest";
pub const STORAGE: &str = "framedblocks:framed_secret_storage";
const SLOTS: usize = 27;
/// How long a lid moves, in ticks.
const MOVES: i64 = 10;

type Pos = [i32; 3];

pub fn register(registrar: &mut dyn Registrar) {
    for id in [CHEST, STORAGE] {
        let block = registrar.block_key(id);
        registrar.block_container(&block, container(SLOTS));
    }
}

/// Everything may go in and out on all sides.
pub fn container(slots: usize) -> ModContainer {
    let all = || (0..slots).collect::<Vec<_>>();
    let menu = if slots == SLOTS { "minecraft:generic_9x3" } else { "minecraft:generic_9x6" };
    ModContainer { slots, faces: std::array::from_fn(|_| all()), inputs: all(), outputs: all(), menu: Some(menu.into()) }
}

fn number() -> u16 {
    static NUMBER: LazyLock<u16> = LazyLock::new(|| tables().number(CHEST).expect("the mod has a chest"));
    *NUMBER
}

/// The chest at `state`: its block and its state in the original.
fn chest(state: BlockState) -> Option<(&'static Block, State)> {
    let (at, own) = states::known(state).filter(|(at, _)| *at == number())?;
    Some((&tables().blocks[usize::from(at)], own))
}

fn dir(name: &str) -> Option<Dir> {
    Dir::ALL.into_iter().find(|dir| dir.name() == name)
}

/// `Direction.getClockWise`.
fn clockwise(dir: Dir) -> Dir {
    match dir {
        Dir::North => Dir::East,
        Dir::East => Dir::South,
        Dir::South => Dir::West,
        Dir::West => Dir::North,
        up_or_down => up_or_down,
    }
}

/// Where the other half of a double chest is: `getConnectionDirection`.
fn toward(block: &Block, own: State) -> Option<Dir> {
    let facing = dir(block.get(own, "facing")?)?;
    match block.get(own, "type")? {
        "left" => Some(clockwise(facing)),
        "right" => Some(clockwise(facing).opposite()),
        _ => None,
    }
}

fn beside(pos: Pos, side: Dir) -> Pos {
    let by = side.normal();
    std::array::from_fn(|i| pos[i] + by[i])
}

/// The other half of the chest `state` at `pos`, and whether this one is the right half, whose things come first:
/// `DoubleBlockCombiner.combineWithNeigbour`.
pub fn partner(pos: Pos, state: BlockState, at: impl Fn(Pos) -> Option<BlockState>) -> Option<(Pos, bool)> {
    let (block, own) = chest(state)?;
    let other = beside(pos, toward(block, own)?);
    let (_, there) = chest(at(other)?)?;
    let kind = |state| block.get(state, "type");
    let fits = kind(there) != Some("single") && kind(there) != kind(own) && block.get(there, "facing") == block.get(own, "facing");
    fits.then_some((other, kind(own) == Some("right")))
}

pub fn is_chest(state: BlockState) -> bool {
    chest(state).is_some()
}

/// Whether `state` keeps things: a framed chest or a secret storage.
pub fn holds(state: BlockState) -> bool {
    title(state).is_some()
}

/// The player's own game: a click on one opens it, so what's in the hand isn't put down.
pub fn predict(host: &dyn mod_api::ClientHost, click: &mod_api::BlockClick<'_>) -> Option<mod_api::InteractionResult> {
    let state = host.player(click.player)?.entity().level(host)?.block_state(host, click.pos)?;
    (click.hand == mod_api::Hand::Main && holds(state)).then_some(mod_api::InteractionResult::Success)
}

/// The name of what `state` shows when it has none of its own.
pub fn title(state: BlockState) -> Option<&'static str> {
    let (at, _) = states::known(state)?;
    match tables().blocks[usize::from(at)].id {
        CHEST => Some("title.framedblocks.framed_chest"),
        STORAGE => Some("title.framedblocks.framed_secret_storage"),
        _ => None,
    }
}

/// A chest someone has open: the half that was clicked, and the other.
struct Open {
    level: LevelRef,
    halves: [Option<Pos>; 2],
}

#[derive(Default)]
struct Chests {
    open: Vec<Open>,
    /// The ones whose lid is on its way down, and since when.
    closing: Vec<(LevelRef, Pos, i64)>,
}

fn chests() -> MutexGuard<'static, Chests> {
    static CHESTS: LazyLock<Mutex<Chests>> = LazyLock::new(Mutex::default);
    CHESTS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn clear() {
    *chests() = Chests::default();
}

/// `Player.awardStat` of one of the game's own statistics.
pub fn counted(host: &mut dyn ServerHost, player: PlayerRef, what: &str) {
    player.award_stat(host, StatType::Custom, what, 1);
}

/// A player opened or closed the chest at `pos`.
pub fn opened(host: &mut dyn ServerHost, level: LevelRef, pos: Pos, open: bool) {
    let Some(state) = level.block_state(host, pos) else { return };
    if !open {
        let mut chests = chests();
        let Some(at) = chests.open.iter().rposition(|known| known.level == level && known.halves[0] == Some(pos)) else { return };
        let known = chests.open.remove(at);
        drop(chests);
        close(host, &known);
        return;
    }
    if !is_chest(state) {
        return;
    }
    let other = partner(pos, state, |at| level.block_state(host, at));
    let halves = match other {
        Some((other, true)) => [Some(pos), Some(other)],
        Some((other, false)) => [Some(other), Some(pos)],
        None => [Some(pos), None],
    };
    chests().open.push(Open { level, halves: [Some(pos), other.map(|(other, _)| other)] });
    for half in halves.into_iter().flatten() {
        // `FramedChestBlockEntity.doOpen`.
        if level.block_state(host, half).and_then(lid) != Some("opening") {
            turn(host, level, half, "opening");
            sound(host, level, half, "minecraft:block.chest.open");
        }
    }
}

/// `FramedChestBlockEntity.close`, for both halves.
fn close(host: &mut dyn ServerHost, known: &Open) {
    let level = known.level;
    for half in known.halves.into_iter().flatten() {
        if chests().open.iter().any(|other| other.level == level && other.halves.contains(&Some(half)))
            || !level.block_state(host, half).is_some_and(is_chest)
        {
            continue;
        }
        sound(host, level, half, "minecraft:block.chest.close");
        turn(host, level, half, "closing");
        let now = level.game_time(host).unwrap_or(0);
        let mut chests = chests();
        chests.closing.retain(|(at, pos, _)| *at != level || *pos != half);
        chests.closing.push((level, half, now));
    }
}

fn lid(state: BlockState) -> Option<&'static str> {
    let (block, own) = chest(state)?;
    block.get(own, "state")
}

/// Another state for the lid of the chest at `pos`.
fn turn(host: &mut dyn ServerHost, level: LevelRef, pos: Pos, to: &str) {
    let Some(state) = level.block_state(host, pos).filter(|state| is_chest(*state)) else { return };
    let Ok(state) = state.with(&host.block_states(), "state", to) else { return };
    if let Err(error) = level.set_block(host, pos, state, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS) {
        say!("[{}] couldn't move the lid of a chest: {error:?}", crate::ID);
    }
}

/// `FramedChestBlockEntity.playSound`: a double chest sounds once, from between its halves.
fn sound(host: &mut dyn ServerHost, level: LevelRef, pos: Pos, sound: &str) {
    let Some((block, own)) = level.block_state(host, pos).and_then(chest) else { return };
    let mut at = pos.map(|v| f64::from(v) + 0.5);
    match block.get(own, "type") {
        Some("left") => return,
        Some("right") => {
            let by = toward(block, own).map_or([0; 3], Dir::normal);
            at = std::array::from_fn(|i| at[i] + f64::from(by[i]) * 0.5);
        }
        _ => {}
    }
    let pitch = crate::acts::random(host, level) * 0.1 + 0.9;
    level.play_sound_except(host, sound, at, SoundSource::Blocks, 0.5, pitch, None);
}

/// A chest was loaded while its lid came down. Nobody remembers since when, so it's shut at once.
pub fn loaded(level: LevelRef, pos: Pos, state: BlockState) {
    if lid(state) == Some("closing") {
        chests().closing.push((level, pos, i64::MIN / 2));
    }
}

/// The chest at `pos` is no longer loaded: `loaded` sees to its lid when it is again.
pub fn unloaded(level: LevelRef, pos: Pos) {
    chests().closing.retain(|(at, there, _)| *at != level || *there != pos);
}

/// `FramedChestBlockEntity.tick`, every tick of a level, or of the region that has a part of it. Another region's chests have no state here.
pub fn on_level(host: &mut dyn ServerHost, here: LevelRef) {
    if chests().open.is_empty() && chests().closing.is_empty() {
        return;
    }
    // Nobody says that the clicked half was broken.
    let open: Vec<_> = chests().open.iter().filter(|known| known.level == here).filter_map(|known| known.halves[0]).collect();
    for pos in open {
        if here.block_state(host, pos).is_some_and(|state| !is_chest(state)) {
            opened(host, here, pos, false);
        }
    }
    let closing: Vec<_> = chests().closing.iter().filter(|(level, ..)| *level == here).copied().collect();
    for known in closing {
        let (level, pos, since) = known;
        let Some(state) = level.block_state(host, pos) else { continue };
        chests().closing.retain(|other| *other != known);
        if lid(state) != Some("closing") {
            continue;
        }
        if level.game_time(host).unwrap_or(0) - since >= MOVES {
            turn(host, level, pos, "closed");
        } else {
            chests().closing.push((level, pos, since));
        }
    }
}

/// When a player last saw a lid turn around, and what it does since then.
static MOVED: Mutex<Option<HashMap<Pos, (i64, &'static str)>>> = Mutex::new(None);

/// `FramedChestBlockEntity.getLastChangeTime`.
fn moved(pos: Pos, lid: &'static str, now: i64) -> i64 {
    let mut moved = MOVED.lock().unwrap_or_else(|e| e.into_inner());
    let (since, last) = moved.get_or_insert_default().entry(pos).or_insert((0, "closed"));
    if *since == 0 || *last != lid {
        *since = match (*last, lid) {
            ("closing", "opening") | ("opening", "closing") => now - (MOVES - (now - *since)).max(0),
            _ => now,
        };
        *last = lid;
    }
    *since
}

pub fn hide(pos: Pos) {
    if let Some(moved) = MOVED.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        moved.remove(&pos);
    }
}

pub fn hide_all() {
    *MOVED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// How far a lid is open: `FramedChestRenderer.calculateAngle`, before it's turned to its side.
fn angle(lid: &str, since: i64, now: i64, partial: f32) -> f32 {
    let by = ((now - since) as f32 + partial) / 10.0;
    let left = if lid == "closing" { by } else { 1.0 - by };
    ((1.0 - left * left * left) * 90.0).clamp(0.0, 90.0)
}

/// Draws the lid while it isn't shut.
pub struct Lid;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Lid {}

#[mod_api::horizon_part]
impl BlockEntityPart for Lid {
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let Some((block, own)) = block_of(host, event.state) else { return };
        let level = host.client_session().client_level();
        let there = |pos| level.and_then(|level: LevelRef| level.block_state(host, pos));
        let pos = event.pos;
        // The right half first.
        let mut halves = vec![(pos, own)];
        if let Some((other, right)) = partner(pos, event.state, there)
            && let Some((_, state)) = there(other).and_then(chest)
        {
            halves.insert(usize::from(right), (other, state));
        }
        let lids: Vec<_> = halves.into_iter().filter_map(|(pos, state)| Some((pos, block.get(state, "state")?))).collect();
        let Some(lid) = lids.iter().map(|(_, lid)| *lid).find(|lid| *lid != "closed") else { return };
        let draw = &mut *event.draw;
        let now = draw.game_time();
        let since = lids.iter().map(|(pos, lid)| moved(*pos, lid, now)).min().unwrap_or(now);
        let Some(facing) = block.get(own, "facing").and_then(dir) else { return };
        let Some(look) = store::get(pos) else { return };
        let shut = block.with(own, "state", "closed");
        let Some(drawn) = item::lid(number(), shut, &look, picture(block, own)) else { return };

        let angle = angle(lid, since, now, draw.partial()) * if facing.positive() { 1.0 } else { -1.0 };
        let hinge = if facing.positive() { 1.0 } else { 15.0 } / 16.0;
        let x = facing.axis() == 0;
        let angle = if x { angle } else { -angle };
        let pivot = if x { [hinge, 9.0 / 16.0, 0.0] } else { [0.0, 9.0 / 16.0, hinge] };
        moving::draw(host, draw, [pos; 2], &look, drawn, &|at| turn_by(at, x, angle, pivot));
    }

    fn block_entity_render_bounding_box(&self, _: &dyn ClientHost, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
        *event.bounds = [-0.25, 0.5625, -0.25, 1.25, 1.5, 1.25];
    }
}

/// The place `at` after a turn about `pivot`, along x or along z.
fn turn_by(at: [f32; 3], x: bool, angle: f32, pivot: [f32; 3]) -> [f32; 3] {
    let (sin, cos) = angle.to_radians().sin_cos();
    let [dx, dy, dz] = std::array::from_fn(|axis| at[axis] - pivot[axis]);
    let turned = if x { [dx * cos - dy * sin, dx * sin + dy * cos, dz] } else { [dx, dy * cos - dz * sin, dy * sin + dz * cos] };
    std::array::from_fn(|axis| turned[axis] + pivot[axis])
}

/// How the lid of a chest is cut from the block in it: `FramedChestLidGeometry`.
fn picture(block: &Block, own: State) -> &'static Picture {
    static PICTURES: LazyLock<Vec<Picture>> = LazyLock::new(|| {
        let all = [Dir::North, Dir::East, Dir::South, Dir::West].into_iter();
        all.flat_map(|facing| ["single", "left", "right"].map(|kind| [false, true].map(|latch| lid_of(facing, kind, latch)))).flatten().collect()
    });
    let facing = match block.get(own, "facing") {
        Some("north") => 0,
        Some("east") => 1,
        Some("south") => 2,
        _ => 3,
    };
    let kind = match block.get(own, "type") {
        Some("left") => 1,
        Some("right") => 2,
        _ => 0,
    };
    &PICTURES[(facing * 3 + kind) * 2 + usize::from(block.get(own, "latch") == Some("camo"))]
}

fn lid_of(facing: Dir, kind: &str, latch: bool) -> Picture {
    let cut = |edge: Dir, to: f32| Op::Cut { edge, one: to / 16.0, two: to / 16.0 };
    let at = |at: f32| Op::Position(at / 16.0);
    let (right, left) = (clockwise(facing), clockwise(facing).opposite());
    // Cuts the sides that aren't joined.
    let ends = |to: f32| [(right, "left"), (left, "right")].into_iter().filter(move |(_, joined)| kind != *joined).map(move |(side, _)| cut(side, to));
    let joined = |side: Dir| (kind == "right" && side == left) || (kind == "left" && side == right);
    let mut quads = Vec::new();
    for from in Dir::ALL {
        let mut add = |cull: bool, ops: Vec<Op>| quads.push(Cut { from, cull: cull.then_some(from), facing: from, ops: ops.into() });
        let high = [cut(Dir::Up, 14.0), cut(Dir::Down, 7.0)];
        if from.axis() == 1 {
            let mut ops = vec![cut(facing, 15.0), cut(facing.opposite(), 15.0)];
            ops.extend(ends(15.0));
            ops.push(at(if from == Dir::Up { 14.0 } else { 7.0 }));
            add(from == Dir::Down, ops);
        } else if from.axis() == facing.axis() {
            let mut ops = high.to_vec();
            ops.extend(ends(15.0));
            ops.push(at(15.0));
            add(false, ops);
        } else {
            let mut ops = high.to_vec();
            ops.extend([cut(facing, 15.0), cut(facing.opposite(), 15.0)]);
            if !joined(from) {
                ops.push(at(15.0));
            }
            add(joined(from), ops);
        }
        if !latch {
            continue;
        }
        // `FramedChestGeometry.makeChestLatch`.
        let long = if kind == "single" { 9.0 } else { 1.0 };
        if from.axis() == facing.axis() {
            let mut ops = vec![cut(Dir::Down, 9.0), cut(Dir::Up, 11.0)];
            ops.extend(ends(long));
            if from != facing {
                ops.push(at(1.0));
            }
            add(from == facing, ops);
        } else if from.axis() == 1 {
            let mut ops = vec![cut(facing.opposite(), 1.0)];
            ops.extend(ends(long));
            ops.push(at(if from == Dir::Up { 11.0 } else { 9.0 }));
            add(false, ops);
        } else {
            let mut ops = vec![cut(Dir::Down, 9.0), cut(Dir::Up, 11.0), cut(facing.opposite(), 1.0)];
            if !joined(from) {
                ops.push(at(long));
            }
            add(joined(from), ops);
        }
    }
    Picture { all: true, base: false, force_base: false, uncached: false, solid: true, overlay: false, class: "FramedChestLidGeometry", bent: false, quads }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shut chest is its body with the lid on it: what the two show at the top and of the latch is the same.
    #[test]
    fn the_lid_ends_where_a_shut_chest_does() {
        let block = &tables().blocks[usize::from(number())];
        for own in (0..block.states).filter(|own| block.get(*own, "state") == Some("closed")) {
            let whole = &tables().pictures[usize::from(block.picture(own).expect("a chest has a picture"))];
            let lid = picture(block, own);
            // Cuts that don't touch each other may come in any order.
            let sorted = |quad: &Cut| {
                let mut ops: Vec<_> = quad.ops.iter().map(|op| format!("{op:?}")).collect();
                ops.sort();
                ops
            };
            for quad in lid.quads.iter().filter(|quad| quad.from == Dir::Up) {
                assert!(whole.quads.iter().any(|other| other.from == quad.from && other.cull == quad.cull && sorted(other) == sorted(quad)), "{own:?}");
            }
        }
    }

    #[test]
    fn a_lid_that_turns_around_goes_on_from_there() {
        let pos = [1, 2, 3];
        assert_eq!(moved(pos, "opening", 100), 100);
        assert_eq!(moved(pos, "opening", 103), 100);
        // Three ticks open: as if it had been closing for seven.
        assert_eq!(moved(pos, "closing", 103), 96);
        assert_eq!(moved(pos, "opening", 200), 200);
        assert_eq!(angle("opening", 0, 10, 0.0), 90.0);
        assert_eq!(angle("closing", 0, 10, 0.0), 0.0);
    }
}
