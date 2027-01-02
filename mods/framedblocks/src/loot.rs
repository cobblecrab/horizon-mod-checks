//! What falls out of a broken frame beside the block itself: `IFramedBlock.getCamoDrops` and `addAdditionalDrops` of the original.
//!
//! The block itself comes from its loot table, as in the original. Horizon can't be told what `minecraft:dynamic` or a number of our own
//! stands for, so what those give is added afterwards.
use crate::entity::MODIFIERS;
use crate::fluid;
use crate::frame::{Frame, Special};
use crate::overlays;
use crate::settings;
use crate::states;
use crate::tables::tables;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::OnceLock;

use mod_api::{
    BlockDropsEvent, BlockKey, BlockState, BreakBlockEvent, Compound, Hand, Host, ItemDrop, ItemKey, ItemStack, LegacyRandom, LevelHost, LoopSide, LootConditionEvent, LootDropsEvent,
    LootFunctionEvent, RandomSource, ServerHost, Tag,
};

/// The tool that keeps a camo on what it breaks has this.
pub const KEEPS: &str = "framedblocks:retain_camo";
const CAMOS: &str = "framedblocks:camo_list";
const AXE: &str = "framedblocks:framed_axe";

/// The blocks whose tables have no `framedblocks:dynamic_drops`: what is in them is gone.
const BARE: [&str; 7] = [
    "framedblocks:framed_checkered_cube_segment",
    "framedblocks:framed_checkered_slab_segment",
    "framedblocks:framed_checkered_panel_segment",
    "framedblocks:framed_masonry_corner_segment",
    "framedblocks:framed_upper_pyramid_slab",
    "framedblocks:framing_saw",
    "framedblocks:powered_framing_saw",
];

/// What a mod isn't told of a roll of a block's loot table.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Roll {
    /// The tool keeps the camo on the block.
    pub keeps: bool,
    /// How big the explosion is, if it lets a part of it get lost.
    pub blast: Option<f32>,
}

thread_local! {
    static ROLL: Cell<Roll> = const { Cell::new(Roll { keeps: false, blast: None }) };
}

/// The other half of a door that a player breaks with a tool that keeps camos: that half breaks by itself, without a tool. In the original
/// its camo falls out as well or gets lost; here the item of the door gets both (B95).
struct Half {
    level: String,
    pos: [i32; 3],
    camos: Vec<Tag>,
}

thread_local! {
    // What falls is asked for right after, by the same thread. A region breaks things while others end their tick.
    static HALVES: RefCell<Vec<Half>> = const { RefCell::new(Vec::new()) };
}

fn is_empty(camo: &Tag) -> bool {
    camo.get("type").is_none_or(|kind| *kind == Tag::String(crate::camo::EMPTY.into()))
}

/// Before a player breaks a block.
pub fn breaking(host: &dyn ServerHost, event: &BreakBlockEvent<'_>) {
    let Some(player) = host.players().acting_player() else { return };
    let Some(tool) = host.living(player.entity()).and_then(|living| living.hand_item(host, Hand::Main)) else { return };
    let marked = || tool.components().is_some_and(|parts| parts.as_nbt().contains_key(&KEEPS.into()));
    if tool.item().id(host) != AXE && !marked() {
        return;
    }
    let Some(level) = player.entity().level(host) else { return };
    let camo = host.block_entity(level, event.pos).and_then(|entity| entity.data(host)).and_then(|saved| saved.get(&"camo".into()).cloned());
    let level = level.dimension_id();
    let Some((other, camos)) = crate::like::other_half(event.pos, event.state).zip(crate::like::both_halves(level, event.pos, event.state, camo.as_ref())) else { return };
    // A door without any: what falls is a plain one, as in the original. Hit below, the tool itself writes down two empty ones.
    if camos.iter().all(is_empty) {
        return;
    }
    HALVES.with_borrow_mut(|halves| halves.push(Half { level: level.to_owned(), pos: other, camos }));
}

/// At the end of a tick nothing is breaking any more.
pub fn all_broken() {
    HALVES.with_borrow_mut(Vec::clear);
}

/// Just before the table is rolled, for `src/mixins/rolls.rs`.
pub fn rolling(tool: Option<&str>, marked: bool, blast: Option<f32>) {
    ROLL.set(Roll { keeps: marked || tool == Some(AXE), blast });
}

pub fn condition(event: &mut LootConditionEvent<'_>) {
    // `RetainCamoLootCondition`: also what can't be given as an item, such as a fluid.
    if event.kind == KEEPS {
        let fluid = || {
            let saved = event.ctx.place.as_ref()?.block_entity.as_ref()?;
            ["camo", "camo_two"].iter().find_map(|half| fluid::is_saved(saved.get(half)?).then_some(()))
        };
        event.holds = ROLL.get().keeps || fluid().is_some();
    }
}

/// `SplitCamoLootFunction`: only one of the two camos stays on the item.
pub fn function(event: &mut LootFunctionEvent<'_>) {
    if event.kind != "framedblocks:split_camo" {
        return;
    }
    let half = event.data.get("camo_index").and_then(|at| at.as_u64()).unwrap_or(0) as usize;
    let Some(at) = event.stack.components.iter().position(|(name, _)| name == CAMOS) else {
        return;
    };
    let (_, camos) = event.stack.components.remove(at);
    let camo = match camos {
        Some(Tag::List(camos)) => camos.get(half).cloned(),
        _ => None,
    };
    if let Some(camo) = camo.filter(|camo| !is_empty(camo)) {
        event.stack.components.push((CAMOS.into(), Some(Tag::List(vec![camo]))));
    }
}

struct Items {
    blocks: HashMap<BlockKey, ItemKey>,
    own: HashMap<&'static str, ItemKey>,
    /// Every item by its name, for what hangs in an item frame.
    all: HashMap<String, ItemKey>,
}

impl Items {
    fn of(&self, block: BlockKey) -> Option<ItemKey> {
        self.blocks.get(&block).copied()
    }

    /// A saved stack.
    fn saved(&self, saved: &Compound) -> Option<ItemStack> {
        let Some(Tag::String(id)) = saved.get(&"id".into()) else { return None };
        let mut stack = ItemStack::of(*self.all.get(id.to_string_lossy().as_str())?);
        if let Some(Tag::Compound(parts)) = saved.get(&"components".into()) {
            stack.apply_components(parts).ok()?;
        }
        Some(stack)
    }
}

/// The items of all blocks. While something breaks a mod can't ask for them.
static ITEMS: OnceLock<Items> = OnceLock::new();

pub fn on_server(host: &dyn Host) {
    ITEMS.get_or_init(|| {
        let key = |id: &str| mod_api::Identifier::parse(id).ok().and_then(|id| host.item_key(&id));
        let air = key("minecraft:air");
        let blocks = host.block_keys().into_iter().filter_map(|block| Some((block, host.block_item(block).filter(|item| Some(*item) != air)?)));
        let own = tables().blocks.iter().map(|block| block.item).chain(MODIFIERS.iter().map(|modifier| modifier.item));
        let all = host.item_keys().into_iter().map(|item| (item.id(host).to_string(), item)).collect();
        Items { blocks: blocks.collect(), own: own.filter_map(|id| Some((id, key(id)?))).collect(), all }
    });
}

/// Everything beside the block itself, with whether it is one of those that get lost one by one in a blast.
fn beside(state: BlockState, frame: impl FnOnce(&'static str) -> Option<Frame>, keeps: bool) -> Vec<(ItemStack, bool)> {
    let (Some((number, own)), Some(items)) = (states::known(state), ITEMS.get()) else {
        return Vec::new();
    };
    let block = &tables().blocks[usize::from(number)];
    let mut all = Vec::new();
    let number = |name: &str| block.get(own, name).and_then(|value| value.parse::<u32>().ok());
    let more = match block.id {
        "framedblocks:framed_layered_cube" => number("layers").map_or(0, |layers| layers - 1),
        "framedblocks:framed_board" => number("faces").map_or(0, |faces| faces.count_ones() - 1),
        _ => 0,
    };
    if let Some(item) = items.own.get(block.item).copied()
        && let Some(stack) = ItemStack::new(item, more)
    {
        all.push((stack, false));
    }
    let Some(frame) = frame(block.id).filter(|_| !BARE.contains(&block.id)) else {
        return all;
    };
    if settings::server().consume_camo && !keeps && frame.camos.iter().flatten().all(|camo| camo.fluid().is_none()) {
        let camos = frame.camos.iter().flatten().filter_map(|camo| items.of(camo.state.block()));
        all.extend(camos.map(|item| (ItemStack::of(item), true)));
    }
    let put_on = MODIFIERS.iter().filter(|modifier| (modifier.on)(&frame)).filter_map(|modifier| items.own.get(modifier.item).copied());
    all.extend(put_on.map(|item| (ItemStack::of(item), true)));
    let overlay = frame.overlay.as_deref().and_then(|id| overlays::with(LoopSide::Server, id, |overlay| overlay.item));
    all.extend(overlay.map(|item| (ItemStack::of(item), true)));
    if let Special::Plant(Some(plant)) = frame.special {
        all.extend(items.of(plant).map(|item| (ItemStack::of(item), true)));
    }
    if let Special::Held { item: Some(item), .. } = &frame.special {
        all.extend(items.saved(item).map(|stack| (stack, true)));
    }
    all
}

/// `survives_explosion` for each pool and `explosion_decay` for each item of the original's tables.
fn survive(all: Vec<(ItemStack, bool)>, blast: Option<f32>, mut next: impl FnMut() -> f32) -> Vec<ItemStack> {
    let Some(size) = blast else {
        return all.into_iter().map(|(stack, _)| stack).collect();
    };
    let mut lives = || next() <= 1.0 / size;
    let camos = lives();
    all.into_iter().filter(|(_, single)| if *single { camos && lives() } else { lives() }).map(|(stack, _)| stack).collect()
}

/// Horizon only tells a loot table what a mod's block keeps when a player or an explosion breaks it. Without this a full tank that the
/// wither, a machine or a command breaks would lose what is in it. `item` is that
/// of the block. A pair that drops as two halves has none of it.
fn complete(drops: &mut [ItemDrop], item: Option<ItemKey>, state: BlockState, at: Option<(&str, [i32; 3])>, saved: &Compound, keeps: bool, door: Option<Vec<Tag>>) {
    let given = crate::carried::given(Some(state), at, saved);
    let get = |name: &str| given.get(&name.into()).cloned();
    let camos = match door.map(Tag::List).or_else(|| get(CAMOS)) {
        Some(Tag::List(camos)) if !camos.is_empty() && (keeps || camos.iter().any(fluid::is_saved)) => camos,
        _ => Vec::new(),
    };
    let whole = drops.iter().any(|drop| Some(drop.stack.item()) == item);
    let add = |drop: &mut ItemDrop, name: &str, value: Tag| {
        let there = drop.stack.components().is_some_and(|parts| parts.as_nbt().contains_key(&name.into()));
        if !there && let Err(error) = drop.stack.apply_components(&[(name.into(), value)].into()) {
            say!("[{}] couldn't keep {name} on a dropped block: {error:?}", crate::ID);
        }
    };
    if whole {
        let Some(drop) = drops.iter_mut().find(|drop| Some(drop.stack.item()) == item) else { return };
        if !camos.is_empty() {
            add(drop, CAMOS, Tag::List(camos));
        }
        if let Some(contents) = get(crate::tank::CONTENTS) {
            add(drop, crate::tank::CONTENTS, contents);
        }
    } else {
        for (drop, camo) in drops.iter_mut().zip(camos) {
            if camo.get("type").is_some_and(|kind| *kind != Tag::String(crate::camo::EMPTY.into())) {
                add(drop, CAMOS, Tag::List(vec![camo]));
            }
        }
    }
}

/// Whoever or whatever breaks it, but for explosions.
pub fn drops(host: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) {
    let Some(entity) = event.block_entity else {
        return;
    };
    if event.cancelled || states::known(event.state).is_none() {
        return;
    }
    let Some(saved) = host.block_entity_data(entity) else {
        return;
    };
    let (level, pos) = (event.dimension.key().id(), [event.pos.x, event.pos.y, event.pos.z]);
    let door = HALVES.with_borrow(|halves| halves.iter().find(|half| half.level == level && half.pos == pos).map(|half| half.camos.clone()));
    let keeps = ROLL.get().keeps || door.is_some();
    if let Some((items, (number, _))) = ITEMS.get().zip(states::known(event.state)) {
        let block = &tables().blocks[usize::from(number)];
        if !BARE.contains(&block.id) {
            complete(event.drops, items.own.get(block.item).copied(), event.state, Some((level, pos)), &saved, keeps, door);
        }
    }
    let blocks = host.block_states();
    let name = |id: &str| {
        if id.contains(':') { id.to_owned() } else { format!("minecraft:{id}") }
    };
    let frame = |own| Some(Frame::read(Some(own), &blocks, |id| Some(host.block_state_id(&name(id))?.block()), &saved));
    let mut random = LegacyRandom::new(std::hash::RandomState::new().hash_one(0) as i64);
    let mut near = |middle: f64, by: f64| middle + by * (random.next_double() * 2.0 - 1.0);
    for (stack, _) in beside(event.state, frame, keeps) {
        let [x, y, z] = [event.pos.x, event.pos.y, event.pos.z].map(|at| f64::from(at) + 0.5);
        // `Block.popResource`; an item is a quarter of a block high.
        let position = [near(x, 0.25), near(y, 0.25) - 0.125, near(z, 0.25)];
        event.drops.push(ItemDrop::new(stack, position, [near(0.0, 0.1), 0.2, near(0.0, 0.1)], 10));
    }
}

/// An explosion, which is asked for its loot while the blocks are still there.
pub fn blown_up(host: &mut dyn ServerHost, event: &mut LootDropsEvent<'_>) {
    let (Some(_), Some((pos, state))) = (event.context.explosion, event.context.block) else {
        return;
    };
    if states::known(state).is_none() {
        return;
    }
    let Some(level) = host.level(event.context.dimension) else {
        return;
    };
    let Some(saved) = host.block_entity(level, pos).and_then(|entity| entity.data(host)) else {
        return;
    };
    let all = beside(state, |own| Some(Frame::of(host, Some(own), &saved)), false);
    let kept = survive(all, ROLL.get().blast, || crate::acts::random(host, level));
    event.drops.extend(kept);
}
