//! The extra slots of Curios, when it's in the pack: the original's `CuriosIntegration`. Without Curios nobody wears
//! anything.
use super::{ItemKey, ItemStack, ServerHost};
use mod_api::ClientHost;

/// A stack in one of a player's slots: the slot's name, its number there, and what is in it.
pub(crate) type Worn = (String, usize, ItemStack);

/// All that `player` wears, in the order of the slots. Slots only for looks don't count, and slots that are off do
/// (`getCurios`, `getStacks`).
#[cfg(feature = "curios")]
pub(crate) fn all(player: u128) -> Vec<Worn> {
    let worn = curios::server::worn_by(mod_api::Holder::Player(player));
    worn.iter()
        .flat_map(|worn| worn.find_also_off(|_| true))
        .map(|(_, found)| (found.id, found.index, found.stack))
        .collect()
}

#[cfg(not(feature = "curios"))]
pub(crate) fn all(_: u128) -> Vec<Worn> {
    Vec::new()
}

/// Whether `player` wears one of `items`.
pub(crate) fn has(player: u128, items: &[ItemKey]) -> bool {
    all(player).iter().any(|(_, _, stack)| items.contains(&stack.item()))
}

/// `setStackInSlot`. Says whether there is such a slot.
#[cfg(feature = "curios")]
pub(crate) fn put(host: &mut dyn ServerHost, player: u128, id: &str, index: usize, stack: Option<ItemStack>) -> bool {
    let Some(wearer) = host.player(player).map(|player| player.entity()) else {
        return false;
    };
    curios::api::put(host, wearer, id, index, stack)
}

#[cfg(not(feature = "curios"))]
pub(crate) fn put(_: &mut dyn ServerHost, _: u128, _: &str, _: usize, _: Option<ItemStack>) -> bool {
    false
}

/// What the player of this game wears, as their own game knows it.
#[cfg(feature = "curios")]
pub(crate) fn own(host: &dyn ClientHost) -> Vec<ItemStack> {
    let worn = host.local_player().and_then(|player| curios::api::worn_seen(host, player.entity()));
    worn.iter()
        .flat_map(|worn| worn.find_also_off(|_| true))
        .map(|(_, found)| found.stack)
        .collect()
}

#[cfg(not(feature = "curios"))]
pub(crate) fn own(_: &dyn ClientHost) -> Vec<ItemStack> {
    Vec::new()
}
