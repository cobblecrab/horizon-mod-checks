//! How a player gets something back, without the sound of picking something up. The original does it in two ways: `Utils.giveToPlayer`,
//! and `ItemAccess.forPlayerInteraction` of NeoForge for the blocks that were in a frame.
use mod_api::{Hand, Host, ItemKey, ItemStack, PlayerRef, ServerHost};

/// The slots of a hotbar and what is above it.
const MAIN: std::ops::Range<usize> = 0..36;
const OFF: usize = 40;

type Slots = Vec<Option<ItemStack>>;

fn of(stack: &ItemStack, count: u32) -> Option<ItemStack> {
    let mut stack = stack.clone();
    stack.set_count(count).ok()?;
    Some(stack)
}

/// Puts of `stack` in slot `at` what fits. An empty slot takes it only if `empty`.
fn into(slots: &mut Slots, at: usize, stack: &mut Option<ItemStack>, empty: bool, most: u32) {
    let Some(left) = stack else { return };
    let there = match &slots[at] {
        Some(there) if there.is_stackable_with(left) => there.count(),
        None if empty => 0,
        _ => return,
    };
    let by = left.count().min(most.saturating_sub(there));
    if by > 0 {
        slots[at] = of(left, there + by);
        *stack = of(left, left.count() - by);
    }
}

/// `Inventory.add`.
fn added(slots: &mut Slots, selected: usize, stack: &mut Option<ItemStack>, most: u32) {
    for at in [selected, OFF].into_iter().chain(MAIN) {
        into(slots, at, stack, false, most);
    }
    for at in MAIN {
        into(slots, at, stack, true, most);
    }
}

/// `PlayerItemAccess.insert`: in the hand `hand` is, then to what is in the hands, then to the rest.
fn back(slots: &mut Slots, selected: usize, hand: Hand, stack: &mut Option<ItemStack>, most: u32) {
    into(slots, if hand == Hand::Off { OFF } else { selected }, stack, true, most);
    into(slots, selected, stack, false, most);
    into(slots, OFF, stack, false, most);
    for empty in [false, true] {
        for at in MAIN {
            into(slots, at, stack, empty, most);
        }
    }
}

/// Gives `stack` to `player` as `put` does, and throws what is left.
fn give(host: &mut dyn ServerHost, player: PlayerRef, stack: ItemStack, put: impl FnOnce(&mut Slots, usize, &mut Option<ItemStack>, u32)) {
    let mut before = vec![None; OFF + 1];
    for (slot, there) in player.inventory_slots(host).unwrap_or_default() {
        if let Some(place) = before.get_mut(slot as usize) {
            *place = Some(there);
        }
    }
    let selected = player.selected_slot(host).unwrap_or(0);
    let most = host.max_stack_size(stack.item()).unwrap_or(64);
    let (mut slots, mut left) = (before.clone(), Some(stack));
    put(&mut slots, selected, &mut left, most);
    for (at, (was, now)) in before.into_iter().zip(slots).enumerate() {
        if was != now
            && let Err(error) = player.set_inventory_slot(host, at as u32, now)
        {
            say!("[{}] couldn't give an item back: {error:?}", crate::ID);
        }
    }
    if let Some(left) = left
        && !player.has_infinite_materials(host).unwrap_or(false)
        && let Err(error) = player.drop_stack(host, left, false)
    {
        say!("[{}] couldn't throw an item: {error:?}", crate::ID);
    }
}

fn has(host: &dyn Host, player: PlayerRef, places: std::ops::Range<usize>, stack: &ItemStack) -> bool {
    let slots = player.inventory_slots(host).unwrap_or_default();
    slots.iter().any(|(slot, there)| places.contains(&(*slot as usize)) && there.is_stackable_with(stack))
}

/// `Inventory.add`, and what doesn't fit is thrown.
pub fn added_to(host: &mut dyn ServerHost, player: PlayerRef, stack: ItemStack) {
    give(host, player, stack, added);
}

/// `Utils.giveToPlayer`: in creative only what isn't there yet.
pub fn to_player(host: &mut dyn ServerHost, player: PlayerRef, stack: ItemStack) {
    if !(player.has_infinite_materials(host).unwrap_or(false) && has(host, player, 0..OFF + 1, &stack)) {
        give(host, player, stack, added);
    }
}

pub fn item(host: &mut dyn ServerHost, player: PlayerRef, item: ItemKey) {
    to_player(host, player, ItemStack::of(item));
}

/// A block that was in a frame comes back to the hand that took it out.
pub fn from_frame(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, stack: ItemStack) {
    if !player.has_infinite_materials(host).unwrap_or(false) {
        give(host, player, stack, |slots, selected, stack, most| back(slots, selected, hand, stack, most));
    } else if !has(host, player, MAIN, &stack) {
        // `InfiniteMaterialsItemAccess`: in the first place that takes it.
        give(host, player, stack, |slots, _, stack, most| MAIN.for_each(|at| into(slots, at, stack, true, most)));
    }
}
