//! What hangs in the two framed item frames: the original's `FramedItemFrameBlockEntity` and `FramedItemFrameRenderer`. A map in one is
//! sent to the players and drawn by `src/game/maps.rs`, and the name over it is drawn by `src/game/names.rs`.
use crate::cut::Dir;
use crate::entity::{self, Placed, block_of, take_one};
use crate::frame::Special;
use crate::giving;
use crate::states;
use crate::tables::{Block, tables};

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use mod_api::{
    BlockEntityPart, BlockEntitySubmitEvent, BlockSoundType, BlockState, ClientHost, Compound, Hand, Host, InteractionResult, ItemDisplayContext, ItemStack, LevelRef,
    PlayerRef, ServerHost, SoundSource, Tag, Text,
};

const MAP: &str = "minecraft:filled_map";
/// How far from the middle of the block its back is.
const BACK: f32 = 0.498_75;
/// How far from there the item is.
const OUT: f32 = 0.4375;

pub fn is_item_frame(block: &Block) -> bool {
    matches!(block.id, "framedblocks:framed_item_frame" | "framedblocks:framed_glowing_item_frame")
}

fn glows(block: &Block) -> bool {
    block.id == "framedblocks:framed_glowing_item_frame"
}

fn looks(state: BlockState) -> Option<(&'static Block, Dir)> {
    let (number, own) = states::known(state)?;
    let block = &tables().blocks[usize::from(number)];
    is_item_frame(block).then_some(())?;
    Some((block, crate::place::dir(block.get(own, "facing")?)))
}

/// The number of the map in a saved item.
fn map_of(item: &Compound) -> Option<i32> {
    let Some(Tag::Compound(parts)) = item.get(&"components".into()) else { return None };
    let Some(Tag::Int(map)) = parts.get(&"minecraft:map_id".into()) else { return None };
    Some(*map)
}

fn stack(host: &dyn Host, placed: &Placed) -> Option<ItemStack> {
    let Special::Held { item, .. } = &placed.frame.special else { return None };
    ItemStack::from_saved_nbt(host, item.as_ref()?)
}

/// `handleFrameInteraction`, without doing it.
pub fn answer(placed: &Placed, stack: Option<&ItemStack>) -> InteractionResult {
    let has = matches!(&placed.frame.special, Special::Held { item: Some(_), .. });
    if has || stack.is_some() { InteractionResult::Success } else { InteractionResult::TryWithEmptyHand }
}

/// `handleFrameInteraction`: what hangs there is turned, or what the player holds is hung up.
pub fn click(host: &mut dyn ServerHost, placed: &mut Placed, player: PlayerRef, hand: Hand, stack: Option<&ItemStack>) -> InteractionResult {
    let result = answer(placed, stack);
    let Special::Held { item, .. } = &placed.frame.special else { return result };
    if item.is_some() {
        placed.change(host, |frame| {
            if let Special::Held { rotation, .. } = &mut frame.special {
                *rotation = (*rotation + 1) % 8;
            }
        });
        play(host, placed, "rotate_item");
    } else if let Some(stack) = stack {
        let mut one = stack.clone();
        let _ = one.set_count(1);
        let Some(saved) = one.to_saved_nbt(host) else { return result };
        hang(host, placed, Some(saved));
        take_one(host, player, hand, stack);
        play(host, placed, "add_item");
    }
    result
}

/// `removeItem`. How far it was turned stays.
pub fn take(host: &mut dyn ServerHost, placed: &mut Placed, player: PlayerRef) {
    let Some(stack) = stack(host, placed) else { return };
    if let Special::Held { item: Some(item), .. } = &placed.frame.special
        && entity::is(host, &stack, MAP)
        && let Some(map) = map_of(item)
    {
        maps().gone.push((map, placed.pos));
    }
    giving::to_player(host, player, stack);
    hang(host, placed, None);
    play(host, placed, "remove_item");
}

/// `setItem` and `changeMapStateIfNeeded`.
fn hang(host: &mut dyn ServerHost, placed: &mut Placed, saved: Option<Compound>) {
    let map = saved.as_ref().and_then(|item| item.get(&"id".into())).is_some_and(|id| matches!(id, Tag::String(id) if id.to_string_lossy() == MAP));
    placed.change(host, |frame| {
        if let Special::Held { item, .. } = &mut frame.special {
            *item = saved;
        }
    });
    let state = placed.block.with(placed.own, "map_frame", if map { "true" } else { "false" });
    if state != placed.own {
        placed.set_state(host, state);
    }
}

fn play(host: &mut dyn ServerHost, placed: &Placed, what: &str) {
    let sound = format!("minecraft:entity.{}item_frame.{what}", if glows(placed.block) { "glow_" } else { "" });
    // At the block's corner, as in the original.
    placed.level.play_sound_except(host, &sound, placed.pos.map(f64::from), SoundSource::Blocks, 1.0, 1.0, None);
}

/// `getCloneItem`: what a player gets who picks it.
pub fn picked(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> Option<ItemStack> {
    stack(host, &Placed::at(host, level, pos)?)
}

/// What a player's game shows in an item frame.
struct Shown {
    stack: ItemStack,
    /// Only a name that somebody gave it.
    name: Option<Text>,
    map: Option<i32>,
    rotation: i8,
}

#[derive(Default)]
struct Maps {
    /// The maps that hang in a server's levels, by level and place.
    hung: HashMap<(&'static str, [i32; 3]), (i32, BlockState)>,
    /// The maps that were taken down.
    gone: Vec<(i32, [i32; 3])>,
}

static MAPS: Mutex<Option<Maps>> = Mutex::new(None);
static SHOWN: Mutex<Option<HashMap<[i32; 3], Shown>>> = Mutex::new(None);

struct Held<'a, T>(MutexGuard<'a, Option<T>>);

impl<T: Default> std::ops::Deref for Held<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0.as_ref().expect("made by held()")
    }
}

impl<T: Default> std::ops::DerefMut for Held<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0.get_or_insert_default()
    }
}

fn held<T: Default>(of: &'static Mutex<Option<T>>) -> Held<'static, T> {
    let mut held = of.lock().unwrap_or_else(|e| e.into_inner());
    held.get_or_insert_default();
    Held(held)
}

fn maps() -> Held<'static, Maps> {
    held(&MAPS)
}

/// A server's frame changed, or is there now.
pub fn keep(level: &'static str, pos: [i32; 3], state: BlockState, special: &Special) {
    let Special::Held { item, .. } = special else { return };
    let map = item.as_ref().and_then(map_of);
    let mut maps = maps();
    let before = match map {
        Some(map) => maps.hung.insert((level, pos), (map, state)),
        None => maps.hung.remove(&(level, pos)),
    };
    if let Some((before, _)) = before.filter(|(before, _)| Some(*before) != map) {
        maps.gone.push((before, pos));
    }
}

/// The chunk of the frame isn't loaded any more. What is on the map stays.
pub fn forget(level: &str, pos: [i32; 3]) {
    let mut maps = maps();
    if !maps.hung.is_empty() {
        maps.hung.retain(|(other, at), _| *at != pos || *other != level);
    }
}

pub fn clear() {
    *maps() = Maps::default();
}

/// A map that hangs on a wall: its place, its number and which way it looks, as the game's own item frames count that.
pub struct Hung {
    pub pos: [i32; 3],
    pub map: i32,
    pub facing: u8,
}

/// The maps in `level`, for those who see `there` a block. A broken frame doesn't say that it's gone, so it is found here. The original
/// leaves its mark on the map for ever then (B92).
pub fn hung(level: &str, mut there: impl FnMut([i32; 3]) -> Option<BlockState>) -> Vec<Hung> {
    let mut maps = maps();
    let Maps { hung, gone } = &mut *maps;
    let mut found = Vec::new();
    hung.retain(|(other, pos), (map, _)| {
        if *other != level {
            return true;
        }
        let Some(state) = there(*pos) else { return true };
        let Some((_, dir)) = looks(state) else {
            gone.push((*map, *pos));
            return false;
        };
        found.push(Hung { pos: *pos, map: *map, facing: dir.opposite() as u8 });
        true
    });
    found
}

/// The maps that were taken down since the last time.
pub fn gone() -> Vec<(i32, [i32; 3])> {
    std::mem::take(&mut maps().gone)
}

/// A player's game got to know what is in the frame at `pos`.
pub fn show(host: &dyn Host, pos: [i32; 3], special: &Special) {
    let Special::Held { item, rotation, .. } = special else { return };
    let shown = item.as_ref().and_then(|item| {
        let stack = ItemStack::from_saved_nbt(host, item)?;
        let named = matches!(item.get(&"components".into()), Some(Tag::Compound(parts)) if parts.contains_key(&"minecraft:custom_name".into()));
        let name = named.then(|| host.hover_name_text(&stack).ok()).flatten();
        Some(Shown { stack, name, map: map_of(item), rotation: *rotation })
    });
    match shown {
        Some(shown) => held(&SHOWN).insert(pos, shown),
        None => held(&SHOWN).remove(&pos),
    };
}

pub fn hide(pos: [i32; 3]) {
    held(&SHOWN).remove(&pos);
}

pub fn hide_all() {
    held(&SHOWN).clear();
}

/// The name of what hangs at `pos`, and where it is written, counted from the block.
pub fn name(pos: [i32; 3], state: BlockState) -> Option<(Text, [f64; 3])> {
    let (_, dir) = looks(state)?;
    let text = held(&SHOWN).get(&pos)?.name.clone()?;
    let step = dir.normal().map(f64::from);
    Some((text, [0.5 + step[0] * (0.468_75 - 0.3), 0.75 + 0.5, 0.5 + step[2] * (0.468_75 - 0.3)]))
}

/// A step of the way from the block's corner to what hangs there.
pub enum Step {
    Move([f32; 3]),
    Turn([f32; 3], f32),
    Scale(f32),
}

const X: [f32; 3] = [1.0, 0.0, 0.0];
const Y: [f32; 3] = [0.0, 1.0, 0.0];
const Z: [f32; 3] = [0.0, 0.0, 1.0];

/// To an item on the wall `dir` of its block, or to a map: `FramedItemFrameRenderer.submit`.
fn way(dir: Dir, rotation: i8, map: bool) -> Vec<Step> {
    let step = dir.opposite().normal();
    let positive = step.iter().sum::<i32>() > 0;
    let at = |axis: usize| step[axis] as f32 * BACK + if step[axis] == 0 { 0.5 } else if positive { 0.0 } else { 1.0 };
    let mut way = vec![Step::Move([at(0), at(1), at(2)])];
    let to = dir.opposite();
    let yaw = match to {
        Dir::West => 90.0,
        Dir::North => 180.0,
        Dir::East => 270.0,
        _ => 0.0,
    };
    if step[1] != 0 {
        way.push(Step::Turn(X, -90.0 * step[1] as f32));
    }
    way.push(Step::Turn(Y, 180.0 - yaw));
    way.push(Step::Move([0.0, 0.0, OUT]));
    way.push(Step::Turn(Z, 45.0 * f32::from(if map { rotation % 4 * 2 } else { rotation })));
    if map {
        way.extend([Step::Turn(Z, 180.0), Step::Scale(1.0 / 128.0), Step::Move([-64.0, -64.0, -1.0])]);
    } else {
        way.push(Step::Scale(0.5));
    }
    way
}

/// A map to draw: `light` is its own in a glowing frame.
pub struct Drawn {
    pub pos: [i32; 3],
    pub map: i32,
    pub way: Vec<Step>,
    pub light: Option<u32>,
}

pub fn drawn(mut there: impl FnMut([i32; 3]) -> Option<BlockState>) -> Vec<Drawn> {
    let shown = held(&SHOWN);
    let maps = shown.iter().filter_map(|(pos, shown)| Some((pos, shown, shown.map?)));
    maps.filter_map(|(pos, shown, map)| {
        let (block, dir) = looks(there(*pos)?)?;
        // Light from the sky in the lower eight bits, from blocks above them.
        Some(Drawn { pos: *pos, map, way: way(dir, shown.rotation, true), light: glows(block).then_some(0xF0 | 0xD2 << 8) })
    })
    .collect()
}

/// `getVisualRotationYInDegrees`, for a compass.
fn yaw(dir: Dir, rotation: i8) -> f32 {
    // `get2DDataValue`: none for up and down.
    let quarters = match dir.opposite() {
        Dir::South => 0,
        Dir::West => 1,
        Dir::North => 2,
        Dir::East => 3,
        _ => -1,
    };
    let more = 90 * dir.opposite().normal()[1];
    let turned = (180 + quarters * 90 + i32::from(rotation) * 45 + more).rem_euclid(360);
    (if turned >= 180 { turned - 360 } else { turned }) as f32
}

/// How an item frame sounds. Nobody can walk or fall on it.
pub fn sounds(block: &Block) -> Option<BlockSoundType> {
    is_item_frame(block).then_some(())?;
    let of = |what: &str| format!("minecraft:entity.{}item_frame.{what}", if glows(block) { "glow_" } else { "" }).into();
    let none = || "minecraft:intentionally_empty".into();
    Some(BlockSoundType { volume: 1.0, pitch: 1.0, break_sound: of("break"), step: none(), place: of("place"), hit: "minecraft:block.scaffolding.hit".into(), fall: none() })
}

/// Draws what hangs in an item frame.
pub struct Hangs;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Hangs {}

#[mod_api::horizon_part]
impl BlockEntityPart for Hangs {
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let shown = held(&SHOWN);
        let Some(shown) = shown.get(&event.pos) else { return };
        // A map that isn't known yet hangs there as an item.
        if shown.map.is_some_and(|map| host.map_revision(map).is_some()) {
            return;
        }
        let Some((block, _)) = block_of(host, event.state) else { return };
        let Some((_, dir)) = looks(event.state) else { return };
        let draw = &mut *event.draw;
        if glows(block) {
            draw.set_light(0xF0 | 0xF0 << 8);
        }
        draw.push();
        for step in way(dir, shown.rotation, false) {
            match step {
                Step::Move(by) => draw.translate(by),
                Step::Turn(axis, degrees) => draw.rotate_about(axis, degrees, [0.0; 3]),
                Step::Scale(by) => draw.scale([by; 3]),
            }
        }
        draw.item(&shown.stack, ItemDisplayContext::Fixed, Some(yaw(dir, shown.rotation)), 0);
        draw.pop();
    }
}
