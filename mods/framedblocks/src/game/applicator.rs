// The windows of a camo applicator and a framing saw on the server: `crate::game::lan_crafting::fnr_framedblocks_applicator`. A mod's own
// menu only hears of clicks, which then move nothing. These get slots like those of a chest in a cart: a stand-in that lies nowhere in
// the world. So the game itself does every kind of click, and tells us after each of them what is in the slots.
use ::mod_api::ServerHost;
use ::mod_framedblocks::{applicator, saw, saw_window};

use super::*;
use crate::game::api_values::{TryIntoApi, TryIntoEngine};
use crate::lan::menu::{Slots, VEHICLE_KEY_Y};

type Key = (i32, i32, i32);
type Stack = Option<ItemStack>;

/// Carts and boats have the place of their own number, which is never below zero.
fn key(conn: u32) -> Key {
    (i32::MAX - 15, VEHICLE_KEY_Y, -1 - conn as i32)
}

#[derive(Clone, Copy, PartialEq)]
enum Which {
    Applicator,
    Saw,
}

impl Which {
    fn of(menu: &str) -> Option<Self> {
        match menu {
            applicator::MENU => Some(Self::Applicator),
            saw_window::MENU => Some(Self::Saw),
            _ => None,
        }
    }

    /// The slots whose items the player gets back.
    fn back(self) -> std::ops::Range<usize> {
        match self {
            Self::Applicator => applicator::CAMOS..applicator::CAMOS + 1,
            Self::Saw => 0..saw::RESULT,
        }
    }
}

/// The player whose window has these slots.
fn owner(game: &Game<'_>, key: Key) -> Option<(usize, u128, Which)> {
    if key.1 != VEHICLE_KEY_Y || key.2 >= 0 {
        return None;
    }
    let conn = u32::try_from(-1 - key.2).ok()?;
    let guests = &game.lan.as_ref()?.hub.guests;
    let at = guests.iter().position(|guest| guest.conn == conn)?;
    // When a window closes, the player can have no menu any more.
    let uuid = guests[at].uuid;
    Some((at, uuid, if saw_window::is_open(uuid) { Which::Saw } else { Which::Applicator }))
}

fn slots(game: &Game<'_>, key: Key) -> Option<Vec<Stack>> {
    match game.world.block_entities.get(&key)? {
        BlockEntity::Chest(slots) => Some(slots.clone()),
        _ => None,
    }
}

pub fn opening(game: &mut Game<'_>, conn: u32) {
    let Some(guest) = game.lan.as_ref().and_then(|lan| lan.hub.guest(conn)) else { return };
    let uuid = guest.uuid;
    let native = guest.menu.as_ref().filter(|menu| menu.slots == Slots::Native);
    let Some((window, which)) = native.and_then(|menu| Some((menu.window, Which::of(&menu.registry_id)?))) else { return };
    let content = match which {
        Which::Applicator => applicator::opened(&*game, uuid),
        Which::Saw => saw_window::opened(&*game, uuid),
    };
    let Some(content) = content else { return };
    let items = game.items();
    let Ok(content) = content.into_iter().map(|stack| stack.map(|stack| stack.try_into_engine(items)).transpose()).collect::<Result<Vec<Stack>, _>>()
    else {
        return;
    };
    let key = key(conn);
    game.world.block_entities.insert(key, BlockEntity::Chest(content));
    let Some(lan) = game.lan.as_mut() else { return };
    let _ = lan.hub.update_guest(conn, |guest| {
        if let Some(menu) = guest.menu.as_mut() {
            menu.slots = Slots::Block(key);
        }
    });
    lan.hub.resend_menu(conn, window, &game.world);
}

fn read(slots: &[Stack]) -> Option<Vec<Option<::mod_api::ItemStack>>> {
    let slots: Result<Vec<_>, _> = slots.iter().map(|stack| stack.as_ref().map(TryIntoApi::try_into_api).transpose()).collect();
    slots.inspect_err(|error| { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[framedblocks] couldn't read what is in a window: {error:?}"); }).ok()
}

fn written(game: &Game<'_>, slots: Vec<Option<::mod_api::ItemStack>>) -> Option<Vec<Stack>> {
    let items = game.items();
    let slots: Result<Vec<_>, _> = slots.into_iter().map(|stack| stack.map(|stack| stack.try_into_engine(items)).transpose()).collect();
    slots.inspect_err(|error| { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[framedblocks] couldn't change what is in a window: {error:?}"); }).ok()
}

/// After every click, and before the window closes. Says whether these slots are ours.
pub fn stored(game: &mut Game<'_>, key: Key) -> bool {
    let Some((_, uuid, which)) = owner(game, key) else { return false };
    let Some(slots) = slots(game, key).and_then(|slots| read(&slots)) else { return true };
    match which {
        Which::Applicator => applicator::save(&mut *game as &mut dyn ServerHost, uuid, slots),
        Which::Saw => {
            if let Some(result) = saw_window::result(&*game, uuid, &slots)
                && let Some(result) = written(game, vec![result]).and_then(|mut result| result.pop())
                && let Some(BlockEntity::Chest(slots)) = game.world.block_entities.get_mut(&key)
            {
                slots[saw::RESULT] = result;
            }
        }
    }
    true
}

/// A click that makes something in a framing saw, or that moves things in or out of it with shift. Says whether it was one.
pub fn clicked(game: &mut Game<'_>, conn: u32, click: &play::ContainerClick) -> bool {
    let (slot, button, kind) = (i32::from(click.slot), i32::from(click.button), click.input);
    let key = key(conn);
    let Some((at, uuid, Which::Saw)) = owner(game, key) else { return false };
    let Some(guest) = game.lan.as_ref().and_then(|lan| lan.hub.guest(conn)) else { return false };
    let window = guest.menu.as_ref().filter(|menu| menu.slots == Slots::Block(key) && menu.window == click.container && menu.drag.is_none());
    let Some(window) = window.map(|menu| menu.window) else { return false };
    if guest.spectator() || guest.dead || !saw_window::is_ours(slot, kind) {
        return false;
    }
    change(game, conn, (at, uuid, window), |game, hands| {
        let what = (slot as usize, button, kind);
        saw_window::clicked(&mut *game as &mut dyn ServerHost, uuid, hands, what).unwrap_or_default()
    })
}

/// Changes what is in a player's framing saw, inventory and hands. `how` says what falls on the ground.
fn change(
    game: &mut Game<'_>, conn: u32, (at, uuid, window): (usize, u128, i32), how: impl FnOnce(&mut Game<'_>, &mut saw_window::Hands) -> Vec<::mod_api::ItemStack>,
) -> bool {
    let key = key(conn);
    let Some(own) = slots(game, key) else { return false };
    let Some(guest) = game.lan.as_ref().and_then(|lan| lan.hub.guest(conn)).filter(|guest| guest.uuid == uuid) else { return false };
    let (hotbar, middle) = guest.inventory.split_at(9);
    let all: Vec<Stack> = own.into_iter().chain(middle[..saw_window::MIDDLE].iter().cloned()).chain(hotbar.iter().cloned()).collect();
    let (Some(slots), Some(mut hands)) = (read(&all), read(&[guest.offhand.clone(), guest.carried.clone()])) else { return false };
    let mut hands = saw_window::Hands { slots, carried: hands.pop().flatten(), offhand: hands.pop().flatten() };
    let before = hands.clone();
    let thrown = how(&mut *game, &mut hands);
    if hands != before {
        let Some(mut all) = written(game, hands.slots) else { return true };
        let Some(mut others) = written(game, vec![hands.offhand, hands.carried]) else { return true };
        let hotbar = all.split_off(saw::SLOTS + saw_window::MIDDLE);
        let middle = all.split_off(saw::SLOTS);
        game.world.block_entities.insert(key, BlockEntity::Chest(all));
        if let Some(lan) = game.lan.as_mut() {
            let _ = lan.hub.update_guest(conn, |guest| {
                for (to, from) in guest.inventory.iter_mut().zip(hotbar.into_iter().chain(middle)) {
                    *to = from;
                }
                guest.carried = others.pop().flatten();
                guest.offhand = others.pop().flatten();
            });
        }
    }
    if let Some(lan) = game.lan.as_mut() {
        lan.hub.resend_menu(conn, window, &game.world);
    }
    let thrown = written(game, thrown.into_iter().map(Some).collect()).unwrap_or_default();
    if !thrown.is_empty() {
        game.drop_guest_items_thrown(at, thrown.into_iter().flatten().collect());
    }
    true
}

/// The window closes: what still lies in it goes back to the player, as `AbstractContainerMenu.clearContainer` does.
pub fn closing(game: &mut Game<'_>, conn: u32, key: Key) {
    let Some((at, uuid, which)) = owner(game, key) else { return };
    stored(game, key);
    match which {
        Which::Applicator => applicator::closed(uuid),
        Which::Saw => saw_window::closed(uuid),
    }
    let left: Vec<ItemStack> = match game.world.block_entities.get_mut(&key) {
        Some(BlockEntity::Chest(slots)) => slots.get_mut(which.back()).into_iter().flatten().filter_map(Option::take).collect(),
        _ => return,
    };
    if left.is_empty() {
        return;
    }
    let gone = game.lan.as_ref().and_then(|lan| lan.hub.guest(conn)).is_none_or(|guest| guest.dead || guest.disconnect_pending);
    if gone {
        game.drop_guest_items(at, left);
    } else {
        game.lan_place_back(at, left);
    }
}

/// Every tick of the server, before the game looks which windows have to close.
pub fn ticks(game: &mut Game<'_>) {
    let Some(lan) = game.lan.as_ref() else { return };
    let ours = |guest: &crate::lan::guest::Guest| {
        let menu = guest.menu.as_ref().filter(|menu| menu.slots == Slots::Block(key(guest.conn)))?;
        Some((guest.conn, guest.uuid, Which::of(&menu.registry_id)?))
    };
    let open: Vec<(u32, u128, Which)> = lan.hub.guests.iter().filter_map(ours).collect();
    for (conn, uuid, which) in open {
        let key = key(conn);
        if which == Which::Saw {
            // The + button of Just Enough Items.
            if saw_window::waits(uuid) {
                let guest = game.lan.as_ref().and_then(|lan| Some((lan.hub.guests.iter().position(|guest| guest.conn == conn)?, lan.hub.guest(conn)?.menu.as_ref()?.window)));
                if let Some((at, window)) = guest {
                    change(game, conn, (at, uuid, window), |game, hands| saw_window::fill(&*game, uuid, hands));
                }
            }
            match saw_window::tick(&*game, uuid) {
                None => game.guest_close_menus_and_tell(conn),
                Some(true) => {
                    stored(game, key);
                }
                Some(false) => {}
            }
            continue;
        }
        let before = slots(game, key).and_then(|mut slots| slots.get_mut(applicator::CAMOS).and_then(Option::take));
        let Ok(input) = before.as_ref().map(TryIntoApi::try_into_api).transpose() else { continue };
        let Some(left) = applicator::tick(&mut *game as &mut dyn ServerHost, uuid, input) else {
            game.guest_close_menus_and_tell(conn);
            continue;
        };
        let Ok(left) = left.map(|stack| stack.try_into_engine(game.items())).transpose() else { continue };
        if left != before
            && let Some(BlockEntity::Chest(slots)) = game.world.block_entities.get_mut(&key)
        {
            slots[applicator::CAMOS] = left;
        }
    }
}
