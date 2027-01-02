//! The station of `rules.rs`, in the game.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::OnceLock;

use mod_api::{
    BlockEntityRef, BlockEntityTickEvent, BlockEntityTickReply, BlockSide, Capability, Compound, ENERGY, Host,
    HostTransaction, ITEM_ENERGY, ITEMS, ItemKey, ItemResource, ItemStack, LevelRef, PlayerRef, ResourceHandler,
    ServerHost, Tag, Transaction,
};

use crate::energy_store::{self, Limits, held};
use crate::rules::{self, CHARGE, FUEL, Fuel, TO_ITEM};
use crate::{MOD_ID, settings};

/// The item's own power.
pub const POWER: &str = "charginggadgets:energy";
/// Where the menu's numbers end and this station's capacity lies: `rules::shown`.
const CAPACITY: usize = 4;

/// An empty bucket may lie in the fuel slot.
pub static BUCKET: OnceLock<ItemKey> = OnceLock::new();

fn setting() -> u32 {
    u32::try_from(settings::get().most).unwrap_or(0)
}

/// How much this station holds: the setting of the moment it was placed or loaded.
fn capacity(data: &[i32]) -> u32 {
    data.get(CAPACITY).and_then(|most| u32::try_from(*most).ok()).unwrap_or_else(setting)
}

pub fn limits(host: &mut dyn ServerHost, at: BlockSide) -> Limits {
    let data = host.block_entity(at.level, at.pos).and_then(|entity| entity.data_slots(host));
    let capacity = capacity(data.as_deref().unwrap_or(&[]));
    Limits { capacity, insert: capacity, extract: 0 }
}

/// Another machine put power in: an open screen shows it in the next tick, also when the station had its own tick already.
pub fn moved(host: &mut dyn ServerHost, at: BlockSide, held: u32) {
    let Some(station) = host.block_entity(at.level, at.pos) else { return };
    // Fails only when the station is gone, and then there is nothing to show.
    let _ = station.set_data_slot(host, 0, rules::parts(held));
}

/// A station is placed, or its chunk is loaded.
pub fn loaded(host: &mut dyn ServerHost, entity: BlockEntityRef) {
    let Some(saved) = entity.data(host) else { return };
    let shown = rules::shown(&saved, setting()).to_vec();
    if let Err(error) = entity.set_data_slots(host, shown) {
        say!("[{MOD_ID}] couldn't set up a station: {error:?}");
    }
}

/// While the clock stands still, a new station hasn't been set up yet. In Java its screen shows its numbers then too.
pub fn opens(host: &mut dyn ServerHost, pos: [i32; 3]) {
    let level = host.players().acting_player().and_then(|player| player.entity().level(host));
    let Some(station) = level.and_then(|level| host.block_entity(level, pos)) else { return };
    if station.data_slots(host).is_none_or(|shown| shown.len() <= CAPACITY) {
        loaded(host, station);
    }
}

fn burn_time(host: &dyn Host, item: ItemKey) -> i32 {
    host.item_burn_time(item).unwrap_or(0)
}

/// Whether the slot takes it. What can be charged is known by its kind of item, as far as a client can tell.
pub fn takes(host: &dyn Host, slot: usize, item: ItemKey) -> bool {
    match slot {
        FUEL => BUCKET.get() == Some(&item) || burn_time(host, item) > 0,
        CHARGE => ITEM_ENERGY.covers(host, item),
        _ => true,
    }
}

/// The fuel slot of a station that has its tick.
struct FuelSlot<'a> {
    host: &'a dyn Host,
    slot: &'a mut Option<ItemStack>,
}

impl Fuel for FuelSlot<'_> {
    fn burn_time(&self) -> i32 {
        self.slot.as_ref().map_or(0, |stack| burn_time(self.host, stack.item()))
    }
    fn use_one(&mut self) {
        let Some(stack) = self.slot.take() else { return };
        // As a furnace does. In the original the whole stack turns into what one of them leaves (PORT.md, B32).
        *self.slot = match stack.count() {
            1 => self.host.item_crafting_remainder(&stack),
            _ => stack.shrink(1),
        };
    }
}

thread_local! {
    /// The station that had its tick last, when its next one would change nothing.
    static IDLE: Cell<Option<[i32; 3]>> = const { Cell::new(None) };
    /// The item each station charged last, as it lay there afterwards.
    static CHARGED: RefCell<HashMap<[i32; 3], ItemStack>> = RefCell::default();
}

/// Whether the station here, which had its tick just now, may sleep until something changes it.
pub fn may_sleep(pos: [i32; 3]) -> bool {
    IDLE.take() == Some(pos)
}

pub fn tick(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    let station = &mut *event.entity;
    let capacity = capacity(&station.data);
    let items = &mut station.items;
    if items.len() <= CHARGE {
        items.resize(CHARGE + 1, None);
    }
    let mut changed = rules::complete(&mut station.nbt);
    changed |= rules::try_burn(&mut station.nbt, capacity, &mut FuelSlot { host, slot: &mut items[FUEL] });
    let charges = items[CHARGE].as_ref().is_some_and(|stack| ITEM_ENERGY.covers(host, stack.item()));
    if charges {
        changed |= charge(host, event.pos, &mut station.nbt, &mut items[CHARGE]);
    }
    let shown = rules::shown(&station.nbt, capacity);
    if station.data != shown {
        station.data = shown.to_vec();
        changed = true;
    }
    if !changed {
        *event.reply = BlockEntityTickReply::Unchanged;
    }
    // Something that burns 0 ticks could burn after the data is loaded again, so only what can't burn at all counts.
    let burns = items[FUEL].as_ref().is_some_and(|stack| host.item_burn_time(stack.item()).is_some());
    IDLE.set(rules::may_sleep(&station.nbt, capacity, burns, charges).then_some(event.pos));
}

/// `chargeItem`. Whether power went into the item.
fn charge(host: &mut dyn ServerHost, pos: [i32; 3], saved: &mut Compound, slot: &mut Option<ItemStack>) -> bool {
    let amount = held(saved).min(TO_ITEM);
    let Some(stack) = slot.clone().filter(|_| amount > 0) else { return false };
    let left = CHARGED.with_borrow_mut(|charged| charged.remove(&pos));
    let known = stack.count() == 1 && left.as_ref() == Some(&stack);
    let done = host.transaction(|host, tx| {
        let place = host.scratch_slots(tx, stack).ok().flatten().ok_or(())?;
        let item = place.capability(host, &ITEM_ENERGY).ok_or(())?;
        // The original asks first whether 1 goes in, and puts it back. A pile of batteries takes only as many as it
        // has batteries, so it's never charged. An item that was charged the tick before gave that answer already.
        let mut takes_one = known;
        if !known {
            let _ = host.transaction(|host, tx| {
                takes_one = item.insert(host, tx, 1) > 0;
                Err::<(), ()>(())
            });
        }
        if !takes_one {
            return Err(());
        }
        let went = item.insert(host, tx, amount);
        match host.scratch_take_slots(tx, &place) {
            Some((now, None)) if went > 0 => Ok((now, went)),
            _ => Err(()),
        }
    });
    let Ok((now, went)) = done else { return false };
    if let Some(now) = now.as_ref().filter(|now| now.count() == 1) {
        CHARGED.with_borrow_mut(|charged| {
            // Stations that were broken or unloaded stay behind here.
            if charged.len() >= 4096 {
                charged.clear();
            }
            charged.insert(pos, now.clone())
        });
    }
    *slot = now;
    energy_store::take_out(saved, went);
    true
}

/// The slots as pipes and hoppers see them.
pub struct Slots(Capability<dyn ResourceHandler<ItemResource>>);

thread_local! {
    static BENEATH: Cell<bool> = const { Cell::new(false) };
}

/// The game's own slots with the original's rules over them. None when that is what asks.
pub fn slots(host: &mut dyn ServerHost, at: BlockSide) -> Option<Box<dyn ResourceHandler<ItemResource>>> {
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            BENEATH.set(false);
        }
    }
    if BENEATH.replace(true) {
        return None;
    }
    let _back = Back;
    Some(Box::new(Slots(at.level.capability(host, &ITEMS, at.pos, at.side)?)))
}

impl ResourceHandler<ItemResource> for Slots {
    fn set_max_stack_size(&self, host: &mut dyn ServerHost, tx: &Transaction, limit: u32) -> bool {
        self.0.set_max_stack_size(host, tx, limit)
    }
    fn backing(&self, host: &mut dyn ServerHost, slot: usize) -> Option<mod_api::StorageSlot> {
        self.0.backing(host, slot)
    }
    fn size(&self, host: &mut dyn ServerHost) -> usize {
        self.0.size(host)
    }
    fn resource(&self, host: &mut dyn ServerHost, slot: usize) -> Option<ItemResource> {
        self.0.resource(host, slot)
    }
    fn amount(&self, host: &mut dyn ServerHost, slot: usize) -> u32 {
        self.0.amount(host, slot)
    }
    fn capacity(&self, host: &mut dyn ServerHost, slot: usize, item: &ItemResource) -> u32 {
        self.0.capacity(host, slot, item)
    }
    fn is_valid(&self, host: &mut dyn ServerHost, slot: usize, item: &ItemResource) -> bool {
        takes(host, slot, item.item()) && self.0.is_valid(host, slot, item)
    }
    fn insert(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        slot: usize,
        item: &ItemResource,
        amount: u32,
    ) -> u32 {
        // Nothing goes on top of what is being charged.
        if !takes(host, slot, item.item()) || (slot == CHARGE && self.0.amount(host, slot) > 0) {
            return 0;
        }
        self.0.insert(host, tx, slot, item, amount)
    }
    fn extract(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        slot: usize,
        item: &ItemResource,
        amount: u32,
    ) -> u32 {
        self.0.extract(host, tx, slot, item, amount)
    }
}

/// The most of this that lie on each other.
fn most(host: &dyn Host, stack: &ItemStack) -> u32 {
    let own = stack.components().and_then(|all| match all.as_nbt().get(&"minecraft:max_stack_size".into()) {
        Some(Tag::Int(most)) => u32::try_from(*most).ok(),
        _ => None,
    });
    own.or_else(|| host.max_stack_size(stack.item())).unwrap_or(64)
}

/// The station's own slots in the menu, before those of the player.
const OWN: usize = CHARGE + 1;

fn sized(stack: &ItemStack, count: u32) -> Option<ItemStack> {
    let mut stack = stack.clone();
    stack.set_count(count).ok().map(|()| stack)
}

/// A shift-click on `slot` of the menu: the station's two, 27 of the player and then the hotbar. The hotbar fills first,
/// and what can be charged goes to its own slot also when it burns. Horizon's own way would start at the other end.
/// Whether it was a station.
pub fn quick_move(host: &mut dyn ServerHost, pos: [i32; 3], slot: usize) -> bool {
    move_stack(host, pos, slot).is_some()
}

type Slot = Option<ItemStack>;

/// Who clicks, the station here, its two slots and the 36 of the player.
fn all_slots(host: &mut dyn ServerHost, pos: [i32; 3]) -> Option<(PlayerRef, BlockEntityRef, Vec<Slot>, Vec<Slot>)> {
    let player = host.players().acting_player()?;
    let level = player.entity().level(host)?;
    let station = host.block_entity(level, pos)?;
    if station.kind(host)?.id(host) != crate::KIND {
        return None;
    }
    let mut carried = vec![None; 36];
    for (slot, stack) in player.inventory_slots(host)? {
        if let Some(place) = carried.get_mut(slot as usize) {
            *place = Some(stack);
        }
    }
    let mut own = Vec::with_capacity(OWN);
    for slot in 0..OWN {
        own.push(station.item_slot(host, slot as u32).ok()?);
    }
    Some((player, station, own, carried))
}

/// A double-click with `held` on the pointer: how many more there are on it now. The original's menu has the station's
/// slots, the hotbar and then the rest, and takes in that order. In Horizon's the hotbar is last. `back` is the other way.
pub fn gather(host: &mut dyn ServerHost, pos: [i32; 3], held: &ItemStack, back: bool) -> u32 {
    let Some((player, station, own, carried)) = all_slots(host, pos) else { return 0 };
    let there = own.iter().chain(&carried).enumerate();
    let mut same: Vec<_> = there
        .filter_map(|(slot, stack)| Some((slot, stack.as_ref().filter(|stack| stack.is_stackable_with(held))?.count())))
        .collect();
    if back {
        same.reverse();
    }
    let from = rules::gather(held.count(), most(host, held), &same);
    let had = |slot: usize| same.iter().find(|(there, _)| *there == slot).map_or(0, |(_, count)| *count);
    let took = from.iter().map(|(slot, left)| had(*slot) - left).sum();
    let done = host.transaction(|host, tx| {
        for (slot, left) in from {
            let left = sized(held, left);
            match slot.checked_sub(OWN) {
                Some(slot) => player.set_inventory_slot(host, slot as u32, left).map_err(|error| format!("{error:?}"))?,
                None => {
                    station.set_item_slot(host, tx, slot as u32, left).map_err(|error| format!("{error:?}"))?;
                }
            }
        }
        Ok::<_, String>(())
    });
    match done {
        Ok(()) => took,
        Err(error) => {
            say!("[{MOD_ID}] couldn't gather a stack: {error}");
            0
        }
    }
}

fn move_stack(host: &mut dyn ServerHost, pos: [i32; 3], slot: usize) -> Option<()> {
    let (player, station, own, carried) = all_slots(host, pos)?;
    let from = match slot {
        0..OWN => slot,
        2..29 => slot - OWN + 9,
        29..38 => slot - 29,
        _ => return Some(()),
    };
    let Some(stack) = (if slot < OWN { &own } else { &carried })[from].clone() else { return Some(()) };
    let (most, mut left) = (most(host, &stack), stack.count());
    let go = |left: &mut u32, slots: &[Option<ItemStack>]| {
        rules::give(left, most, slots, ItemStack::count, |there| there.is_stackable_with(&stack))
    };
    let done = if slot < OWN {
        let into = go(&mut left, &carried);
        host.transaction(|host, tx| {
            for (slot, count) in into {
                player.set_inventory_slot(host, slot as u32, sized(&stack, count)).map_err(|error| format!("{error:?}"))?;
            }
            station.set_item_slot(host, tx, from as u32, sized(&stack, left)).map_err(|error| format!("{error:?}"))?;
            Ok::<_, String>(())
        })
    } else {
        let place = [CHARGE, FUEL].into_iter().filter(|slot| takes(host, *slot, stack.item()));
        // The game clicks again as long as something goes, so what didn't fit to be charged may still go to the fuel.
        let into: Vec<_> = place.filter_map(|slot| Some((slot, go(&mut left, &own[slot..=slot]).first()?.1))).collect();
        if into.is_empty() {
            return Some(());
        }
        host.transaction(|host, tx| {
            player.set_inventory_slot(host, from as u32, sized(&stack, left)).map_err(|error| format!("{error:?}"))?;
            for (slot, count) in into {
                station.set_item_slot(host, tx, slot as u32, sized(&stack, count)).map_err(|error| format!("{error:?}"))?;
            }
            Ok::<_, String>(())
        })
    };
    if let Err(error) = done {
        say!("[{MOD_ID}] couldn't move a stack: {error}");
    }
    Some(())
}

/// The power an item of the station carries.
pub fn power(stack: &ItemStack) -> i32 {
    match stack.components().and_then(|all| all.as_nbt().get(&POWER.into())) {
        Some(Tag::Int(power)) => *power,
        _ => 0,
    }
}

/// `getDrops`: the first station that drops carries the power, also when there is none.
pub fn carry(stack: &mut ItemStack, saved: &Compound) {
    let power = i32::try_from(held(saved)).unwrap_or(i32::MAX);
    if let Err(error) = stack.apply_components(&Compound::from([(POWER.into(), Tag::Int(power))])) {
        say!("[{MOD_ID}] couldn't put the power in a station: {error:?}");
    }
}

/// Whether a command gave the item a station's data that says how much power it has. Data with less than none is refused.
fn says_its_own(stack: &ItemStack) -> bool {
    let data = stack.components().and_then(|all| all.as_nbt().get(&"minecraft:block_entity_data".into()));
    let Some(Tag::Compound(data)) = data else { return false };
    let ours = matches!(data.get(&"id".into()), Some(Tag::String(id)) if id.to_string().is_ok_and(|id| id == crate::KIND));
    ours && data.contains_key(&"energy".into()) && rules::load(&mut data.clone())
}

/// `updateCustomBlockEntityTag`: a placed station takes over what its item carries. In Java the item's data comes after it, so
/// that wins. In Horizon it's there already.
pub fn placed(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], stack: &ItemStack) {
    let power = match power(stack) {
        // Java's placing stops with an error here, before it comes to the item's data.
        ..0 => {
            let nothing = ["energy", "counter", "maxburn"].map(|key| (key.into(), Tag::Int(0)));
            if let Some(station) = host.block_entity(level, pos)
                && let Err(error) = station.replace_data(host, Compound::from(nothing))
            {
                say!("[{MOD_ID}] couldn't empty a station: {error:?}");
            }
            return;
        }
        0 => return,
        power => power.cast_unsigned(),
    };
    if says_its_own(stack) {
        return;
    }
    let Some(store) = level.capability(host, &ENERGY, pos, None) else { return };
    let _ = host.transaction(|host, tx| {
        store.insert(host, tx, power);
        Ok::<_, ()>(())
    });
}
