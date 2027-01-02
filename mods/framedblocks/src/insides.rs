//! The chiseled bookshelf, the shelf and the hopper: the original's are the game's own with a frame around them. Horizon keeps what is in them
//! and `src/game/insides.rs` tells it which of its own they are. A click on the bookshelf, and its state, are here.
use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex};

use mod_api::{
    BlockEntityOnLoadEvent, BlockEntityPart, HostSide,
    BlockClick, BlockHit, BlockState, BlockUpdateFlags, ClientHost, Compound, GameEventContext, Hand, Host, HostBlockStates as _, HostTransaction,
    InteractionResult, ItemStack, LevelRef, ModContainer, PlayerRef, Registrar, ServerHost, SoundSource, StatType, Tag,
};

use crate::cut::Dir;
use crate::entity::{Placed, in_tag, is, take_one};
use crate::giving;
use crate::states;
use crate::tables::{Block, tables};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inside {
    Books,
    Shelf,
    Hopper,
}

const ALL: [(Inside, &str, usize); 3] = [
    (Inside::Books, "framedblocks:framed_chiseled_bookshelf", 6),
    (Inside::Shelf, "framedblocks:framed_shelf", 3),
    (Inside::Hopper, "framedblocks:framed_hopper", 5),
];
/// The slot of a bookshelf that something last went in or out of, -1 for none yet.
pub const LAST: &str = "last_interacted_slot";

/// Whether this block saves [`LAST`].
pub fn keeps_last(block: &Block) -> bool {
    block.id == ALL[0].1
}

type Pos = [i32; 3];

pub fn register(registrar: &mut dyn Registrar) {
    for (inside, id, slots) in ALL {
        let block = registrar.block_key(id);
        let all = || (0..slots).collect::<Vec<_>>();
        let menu = (inside == Inside::Hopper).then(|| "minecraft:hopper".into());
        registrar.block_container(&block, ModContainer { slots, faces: std::array::from_fn(|_| all()), inputs: all(), outputs: all(), menu });
    }
}

/// What `state` is of the three, and how many slots it has.
pub fn of(state: BlockState) -> Option<(Inside, usize)> {
    static NUMBERS: LazyLock<[u16; 3]> = LazyLock::new(|| ALL.map(|(_, id, _)| tables().number(id).expect("a block of the mod")));
    let (number, _) = states::known(state)?;
    let at = NUMBERS.iter().position(|known| *known == number)?;
    Some((ALL[at].0, ALL[at].2))
}

/// For `mixins/only_books.rs`.
pub fn keeps_books(state: BlockState) -> bool {
    is_a(state, Inside::Books)
}

pub fn is_a(state: BlockState, inside: Inside) -> bool {
    of(state).is_some_and(|(there, _)| there == inside)
}

/// The place of `hit` on a front with so many `rows` of three: `SelectableSlotContainer.getHitSlot`.
fn hit_slot(front: Dir, pos: Pos, hit: &BlockHit, rows: i32) -> Option<usize> {
    if hit.face != front.normal() {
        return None;
    }
    let [x, y, z]: [f64; 3] = std::array::from_fn(|i| hit.point[i] - f64::from(pos[i]));
    let across = match front {
        Dir::North => 1.0 - x,
        Dir::South => x,
        Dir::West => z,
        Dir::East => 1.0 - z,
        Dir::Down | Dir::Up => return None,
    };
    let part = |at: f32, parts: i32| ((at * 16.0 / (16.0 / parts as f32)).floor() as i32).clamp(0, parts - 1);
    Some((part(across as f32, 3) + part(1.0 - y as f32, rows) * 3) as usize)
}

pub fn front(host: &dyn Host, state: BlockState) -> Option<Dir> {
    let blocks = host.block_states();
    let facing = state.property(&blocks, "facing").ok()??;
    Dir::ALL.into_iter().find(|dir| dir.name() == facing)
}

fn full(host: &dyn Host, state: BlockState, slot: usize) -> bool {
    state.property(&host.block_states(), &format!("slot_{slot}_occupied")).ok().flatten().is_some_and(|full| full == "true")
}

/// What a click on a bookshelf does: `ChiseledBookShelfBlock`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Does {
    Put(usize),
    Take(usize),
    Nothing(InteractionResult),
}

fn does(host: &dyn Host, state: BlockState, pos: Pos, hit: &BlockHit, stack: Option<&ItemStack>) -> Does {
    let slot = front(host, state).and_then(|front| hit_slot(front, pos, hit, 2));
    match (stack, slot) {
        (Some(stack), _) if !in_tag(host, stack, "minecraft:bookshelf_books") => Does::Nothing(InteractionResult::TryWithEmptyHand),
        (_, None) => Does::Nothing(InteractionResult::Pass),
        (Some(_), Some(slot)) if full(host, state, slot) => Does::Nothing(InteractionResult::TryWithEmptyHand),
        (Some(_), Some(slot)) => Does::Put(slot),
        (None, Some(slot)) if full(host, state, slot) => Does::Take(slot),
        (None, Some(_)) => Does::Nothing(InteractionResult::Consume),
    }
}

fn sound(host: &mut dyn ServerHost, placed: &Placed, what: &str, book: &ItemStack) {
    let kind = if is(host, book, "minecraft:enchanted_book") { ".enchanted" } else { "" };
    let sound = format!("minecraft:block.chiseled_bookshelf.{what}{kind}");
    placed.level.play_sound_except(host, &sound, middle(placed.pos), SoundSource::Blocks, 1.0, 1.0, None);
}

fn middle(pos: Pos) -> [f64; 3] {
    pos.map(|v| f64::from(v) + 0.5)
}

/// Puts `stack` in `slot` of the bookshelf, or takes away what is there.
fn set(host: &mut dyn ServerHost, placed: &Placed, slot: usize, stack: Option<ItemStack>) -> bool {
    let Some(entity) = host.block_entity(placed.level, placed.pos) else { return false };
    let done: Result<bool, ()> = host.transaction(|host, tx| entity.set_item_slot(host, tx, slot as u32, stack).map_err(|_| ()));
    if done != Ok(true) {
        say!("[{}] couldn't change what is in a bookshelf", crate::ID);
        return false;
    }
    changed(host, placed.level, placed.pos);
    true
}

/// A click with something in the hand, after it did nothing to the frame.
pub fn click(host: &mut dyn ServerHost, placed: &Placed, player: PlayerRef, hand: Hand, stack: &ItemStack, hit: &BlockHit) -> InteractionResult {
    let slot = match does(host, placed.state(), placed.pos, hit, Some(stack)) {
        Does::Put(slot) => slot,
        Does::Nothing(result) => return result,
        Does::Take(_) => return InteractionResult::Pass,
    };
    let mut one = stack.clone();
    if one.set_count(1).is_err() || !set(host, placed, slot, Some(one)) {
        return InteractionResult::Pass;
    }
    let item = stack.item().id(host);
    player.award_stat(host, StatType::Used, &item, 1);
    take_one(host, player, hand, stack);
    sound(host, placed, "insert", stack);
    InteractionResult::Success
}

/// A click that wants no item.
pub fn click_empty(host: &mut dyn ServerHost, placed: &Placed, player: PlayerRef, hit: &BlockHit) -> InteractionResult {
    let slot = match does(host, placed.state(), placed.pos, hit, None) {
        Does::Take(slot) => slot,
        Does::Nothing(result) => return result,
        Does::Put(_) => return InteractionResult::Pass,
    };
    let book = host.block_entity(placed.level, placed.pos).and_then(|entity| entity.item_slot(host, slot as u32).ok().flatten());
    if let Some(book) = book.filter(|_| set(host, placed, slot, None)) {
        sound(host, placed, "pickup", &book);
        giving::added_to(host, player, book);
    }
    let told = GameEventContext { source_entity: Some(player.entity()), affected_state: None };
    placed.level.game_event(host, "minecraft:block_change", middle(placed.pos), told);
    InteractionResult::Success
}

/// What is in the bookshelf at `pos` isn't what its state shows: `ChiseledBookShelfBlockEntity.updateState`.
pub fn changed(host: &mut dyn ServerHost, level: LevelRef, pos: Pos) {
    let Some(state) = level.block_state(host, pos).filter(|state| is_a(*state, Inside::Books)) else { return };
    let Some(entity) = host.block_entity(level, pos) else { return };
    let holds: [bool; 6] = std::array::from_fn(|slot| matches!(entity.item_slot(host, slot as u32), Ok(Some(_))));
    let Some(slot) = (0..6).rev().find(|slot| holds[*slot] != full(host, state, *slot)) else { return };
    let mut new = state;
    for (slot, holds) in holds.into_iter().enumerate() {
        let Ok(next) = new.with(&host.block_states(), &format!("slot_{slot}_occupied"), if holds { "true" } else { "false" }) else { return };
        new = next;
    }
    if let Some(mut data) = entity.data(host) {
        data.insert(LAST.into(), Tag::Int(slot as i32));
        let _ = entity.replace_data_quiet(host, data);
    }
    if let Err(error) = level.set_block(host, pos, new, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS) {
        say!("[{}] couldn't show what is in a bookshelf: {error:?}", crate::ID);
    }
    level.game_event(host, "minecraft:block_change", middle(pos), GameEventContext { source_entity: None, affected_state: Some(new) });
}

fn slots(saved: &Compound) -> impl Iterator<Item = i32> {
    let items = match saved.get(&"Items".into()) {
        Some(Tag::List(items)) => items.to_vec(),
        _ => Vec::new(),
    };
    items.into_iter().filter_map(|item| match item.get("Slot") {
        Some(Tag::Byte(slot)) => Some(i32::from(*slot)),
        _ => None,
    })
}

/// How strong a comparator on the side `to` reads it: `None` when Horizon knows that by itself.
pub fn signal(state: BlockState, saved: Option<&Compound>, facing: Option<Dir>, to: Dir) -> Option<i32> {
    Some(match of(state)?.0 {
        Inside::Hopper => return None,
        Inside::Books => match saved.and_then(|saved| saved.get(&LAST.into())) {
            Some(Tag::Int(slot)) => slot + 1,
            _ => 0,
        },
        Inside::Shelf if facing.map(Dir::opposite) != Some(to) => 0,
        Inside::Shelf => saved.map_or(0, |saved| slots(saved).map(|slot| 1 << slot).sum()),
    })
}

/// Where a player sees a framed shelf.
static SEEN: Mutex<BTreeSet<Pos>> = Mutex::new(BTreeSet::new());

pub fn shelves() -> Vec<Pos> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect()
}

pub fn hide(pos: Pos) {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).remove(&pos);
}

pub fn hide_all() {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Tells `src/game/shelf.rs` where shelves are.
pub struct Lies;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Lies {}

#[mod_api::horizon_part]
impl BlockEntityPart for Lies {
    fn block_entity_on_load(&self, host: HostSide, event: &mut BlockEntityOnLoadEvent) {
        if let HostSide::Client(_) = host {
            SEEN.lock().unwrap_or_else(|e| e.into_inner()).insert(event.pos);
        }
    }
}

/// Puts a framed hopper among what the game ticks: `src/loops/hoppers.rs` then does its work.
pub struct Pushes;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Pushes {}

#[mod_api::horizon_part]
impl BlockEntityPart for Pushes {
    fn block_entity_ticks(&self, _: &dyn mod_api::Host, event: &mut mod_api::BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }
}

/// The player's own game: a click on one of the three isn't for what's in the hand.
pub fn predict(host: &dyn ClientHost, click: &BlockClick<'_>) -> Option<InteractionResult> {
    let state = host.player(click.player)?.entity().level(host)?.block_state(host, click.pos)?;
    match of(state)?.0 {
        Inside::Hopper => (click.hand == Hand::Main).then_some(InteractionResult::Success),
        Inside::Shelf => {
            let hits = click.hand == Hand::Main && hit_slot(front(host, state)?, click.pos, &click.hit, 1).is_some();
            (hits && click.stack.is_some()).then_some(InteractionResult::Success)
        }
        Inside::Books => {
            let mut does_it = does(host, state, click.pos, &click.hit, click.stack);
            if does_it == Does::Nothing(InteractionResult::TryWithEmptyHand) {
                if click.hand != Hand::Main {
                    return None;
                }
                does_it = does(host, state, click.pos, &click.hit, None);
            }
            match does_it {
                Does::Nothing(result) => (result == InteractionResult::Consume).then_some(result),
                _ => Some(InteractionResult::Success),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_counted_from_the_top_left_of_the_front() {
        let hit = |face: Dir, point: [f64; 3]| BlockHit::new(point, face.normal(), false);
        let at = |front, point, rows| hit_slot(front, [2, 3, 4], &hit(front, point), rows);
        assert_eq!(at(Dir::South, [2.1, 3.9, 5.0], 2), Some(0));
        assert_eq!(at(Dir::South, [2.9, 3.1, 5.0], 2), Some(5));
        assert_eq!(at(Dir::North, [2.1, 3.9, 4.0], 2), Some(2));
        assert_eq!(at(Dir::West, [2.0, 3.2, 4.5], 2), Some(4));
        assert_eq!(at(Dir::East, [3.0, 3.2, 4.9], 1), Some(0));
        assert_eq!(hit_slot(Dir::East, [2, 3, 4], &hit(Dir::Up, [2.5, 4.0, 4.5]), 1), None);
    }
}
