//! Where the compass of a running search is.
//!
//! The original writes its results to the very item the search began with, wherever that is by then. Some ways to move an
//! item in Java take the item itself along (a number key, the other hand, falling to the ground when its player dies), and
//! others make a new one and leave the old one empty (picking it up with the mouse, a shift click, throwing it). After those
//! the search doesn't find its compass any more, and what was moved keeps saying that it searches.
//!
//! From our own Explorer's Compass (960291d7).
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use mod_api::{
    ENTITY_ITEMS, EntityRef, Host, HostTransaction, ITEMS, ItemEntityRef, ItemKey, ItemPlace, ItemStack, LevelRef, MenuRef,
    MenuSlotBacking, ServerHost,
};

use crate::parts::{self, Change};

/// Which search.
pub type Id = u64;

/// The off hand, as `ItemPlace` counts.
pub const OFF_HAND: i32 = -106;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// A slot of a player, as `ItemPlace` counts them.
    Slot {
        player: u128,
        slot: i32,
    },
    /// The pointer in a player's open menu.
    Pointer {
        player: u128,
    },
    Block {
        level: LevelRef,
        pos: [i32; 3],
        slot: usize,
    },
    Entity {
        entity: EntityRef,
        slot: usize,
    },
    Ender {
        player: u128,
        slot: usize,
    },
    Dropped(ItemEntityRef),
    /// Its player left the game. Who comes back has a new one that only looks the same.
    Gone,
}

/// What is in a spot.
enum Seen {
    /// Not something this part of the server can look at now.
    Elsewhere,
    Empty,
    Item(ItemStack),
}

/// Whether `player` is where this part of the server ticks. With regions on only the one that holds a player knows their
/// selected slot.
pub fn is_here(host: &dyn Host, player: u128) -> bool {
    host.player(player).is_some_and(|player| player.selected_slot(host).is_some())
}

impl Spot {
    fn place(self, host: &dyn Host) -> Option<ItemPlace> {
        Some(match self {
            Self::Slot { player, slot } => ItemPlace::PlayerSlot { player, slot },
            Self::Pointer { player } => host.player(player)?.container_menu(host)?.cursor(),
            Self::Block { level, pos, slot } => ItemPlace::BlockEntity { level, pos, side: None, slot },
            Self::Entity { entity, slot } => ItemPlace::EntitySlot { entity: entity.id(), slot },
            Self::Dropped(item) => ItemPlace::ItemEntity { id: item.entity().id() },
            Self::Ender { .. } | Self::Gone => return None,
        })
    }

    fn see(self, host: &mut dyn ServerHost) -> Seen {
        let here = match self {
            Self::Slot { player, .. } | Self::Ender { player, .. } => is_here(host, player),
            // The game can't say what is on the pointer during that player's own turn.
            Self::Pointer { .. } => self.place(host).is_some(),
            // Only while that dimension has its turn. At the end of the server's tick that is the Overworld.
            Self::Block { level, pos, .. } => level.capability(host, &ITEMS, pos, None).is_some(),
            Self::Entity { entity, .. } => entity.capability(host, &ENTITY_ITEMS, ()).is_some(),
            Self::Dropped(item) => item.stack(host).is_some(),
            Self::Gone => false,
        };
        if !here {
            return Seen::Elsewhere;
        }
        let stack = match self {
            Self::Ender { player, slot } => {
                let chest = host.player(player).and_then(|player| player.ender_chest(host)).unwrap_or_default();
                chest.into_iter().find(|(at, _)| *at as usize == slot).map(|(_, stack)| stack)
            }
            Self::Dropped(item) => item.stack(host),
            _ => self.place(host).and_then(|place| place.stack(host)),
        };
        stack.map_or(Seen::Empty, Seen::Item)
    }

    pub fn is_empty(self, host: &mut dyn ServerHost) -> bool {
        matches!(self.see(host), Seen::Empty)
    }

    /// Changes the item in this spot, which stays the same item.
    pub fn edit(self, host: &mut dyn ServerHost, change: impl FnOnce(&mut ItemStack)) -> bool {
        match self {
            Self::Ender { player, slot } => {
                let Seen::Item(mut stack) = self.see(host) else {
                    return false;
                };
                change(&mut stack);
                host.player(player).is_some_and(|player| player.set_ender_chest_slot(host, slot as u32, Some(stack)).is_ok())
            }
            Self::Dropped(item) => {
                let Some(mut stack) = item.stack(host) else {
                    return false;
                };
                change(&mut stack);
                matches!(item.set_stack(host, stack), Ok(true))
            }
            _ => {
                let Some(place) = self.place(host) else {
                    return false;
                };
                host.transaction(|host, tx| if place.edit(host, tx, change) { Ok(()) } else { Err(()) }).is_ok()
            }
        }
    }
}

/// A slot of the menu that shows only a player's own things, as `ItemPlace` counts.
pub fn own_slot(slot: i32) -> Option<i32> {
    match slot {
        5..=8 => Some(108 - slot),
        9..=35 => Some(slot),
        36..=44 => Some(slot - 36),
        45 => Some(OFF_HAND),
        _ => None,
    }
}

/// The compass in a player's hands, the main one first (`ItemUtils.getHeldItem`).
pub fn held(host: &mut dyn ServerHost, player: u128, compass: ItemKey) -> Option<(Spot, ItemStack)> {
    let selected = host.player(player)?.selected_slot(host)?;
    [selected as i32, OFF_HAND].into_iter().find_map(|slot| {
        let stack = ItemPlace::PlayerSlot { player, slot }.stack(host)?;
        (stack.item() == compass).then_some((Spot::Slot { player, slot }, stack))
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Track {
    spot: Spot,
    /// Where it was before a move that may not happen after all.
    before: Option<Spot>,
}

/// A change that waits for the part of the server that has the compass.
struct Waiting {
    id: Id,
    change: Change,
    ticks: u32,
}

/// Every compass that a search writes to.
#[derive(Default)]
pub struct Carried {
    tracks: HashMap<Id, Track>,
    waiting: Vec<Waiting>,
    /// Compasses that are about to fall to the ground, with what they say. None when the game doesn't let us see it.
    falling: Vec<(Id, Option<ItemStack>)>,
    /// What the slots of each player's open menu show.
    menus: HashMap<u128, (MenuRef, Vec<Option<Spot>>)>,
}

/// After this many ticks nobody will come for a change any more.
const PATIENCE: u32 = 200;

/// What a click does with the item itself, in the way of `AbstractContainerMenu.doClick`.
#[derive(Debug, PartialEq)]
pub enum Click {
    /// The items on both sides swap.
    Swap(Spot, Spot),
    /// Something else takes its place: the item in this spot is a new one from now on.
    Copied(Spot),
    Nothing,
}

/// A click in a menu, with what is there before it.
pub struct Before {
    pub player: u128,
    /// The slot that was clicked, if the mod can follow it.
    pub slot: Option<Spot>,
    pub button: i32,
    pub mode: i32,
    pub slot_is_empty: bool,
    pub pointer_is_empty: bool,
}

impl Before {
    pub fn does(&self) -> Click {
        let Some(slot) = self.slot else {
            return Click::Nothing;
        };
        let pointer = Spot::Pointer { player: self.player };
        match (self.mode, self.slot_is_empty, self.pointer_is_empty) {
            // A mouse button.
            (0, false, true) => Click::Copied(slot),
            (0, true, false) => Click::Copied(pointer),
            (0, false, false) => Click::Swap(slot, pointer),
            // A number key, or the one for the other hand.
            (2, ..) => match self.button {
                0..9 => Click::Swap(slot, Spot::Slot { player: self.player, slot: self.button }),
                40 => Click::Swap(slot, Spot::Slot { player: self.player, slot: OFF_HAND }),
                _ => Click::Nothing,
            },
            _ => Click::Nothing,
        }
    }
}

/// The spot a menu shows in one of its slots.
pub fn spot(player: u128, backing: MenuSlotBacking) -> Option<Spot> {
    Some(match backing {
        MenuSlotBacking::Player(slot) => {
            let slot = match slot {
                0..36 => slot as i32,
                36..40 => slot as i32 + 64,
                _ => OFF_HAND,
            };
            Spot::Slot { player, slot }
        }
        MenuSlotBacking::BlockEntity { level, pos, slot } => Spot::Block { level, pos, slot },
        MenuSlotBacking::Entity { entity, slot } => Spot::Entity { entity, slot },
        MenuSlotBacking::Ender(slot) => Spot::Ender { player, slot },
        _ => return None,
    })
}

impl Carried {
    /// Whether there is nothing to follow.
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn holds(&self, id: Id) -> bool {
        self.tracks.contains_key(&id)
    }

    /// Whether a later search began with the same compass.
    pub fn is_replaced(&self, id: Id) -> bool {
        self.tracks.get(&id).is_some_and(|own| self.tracks.iter().any(|(other, track)| *other > id && track.spot == own.spot))
    }

    /// A search begins with the compass in `spot`. What an earlier one still had to say to it is too late.
    pub fn begin(&mut self, id: Id, spot: Spot) {
        self.hush(spot);
        self.tracks.insert(id, Track { spot, before: None });
    }

    /// The compass in `spot` was changed by its player.
    pub fn hush(&mut self, spot: Spot) {
        let tracks = &self.tracks;
        self.waiting.retain(|waiting| tracks.get(&waiting.id).is_some_and(|track| track.spot != spot));
    }

    pub fn change(&mut self, id: Id, change: Change) {
        if self.holds(id) {
            self.waiting.push(Waiting { id, change, ticks: 0 });
        }
    }

    /// Forgets the compasses of searches that are over.
    pub fn keep(&mut self, running: &HashSet<Id>) {
        let waiting: HashSet<Id> = self.waiting.iter().map(|waiting| waiting.id).collect();
        self.tracks.retain(|id, _| running.contains(id) || waiting.contains(id));
    }

    pub fn menu(&self, player: u128) -> Option<MenuRef> {
        self.menus.get(&player).map(|(menu, _)| *menu)
    }

    pub fn knows(&mut self, player: u128, menu: Option<(MenuRef, Vec<Option<Spot>>)>) {
        match menu {
            Some(menu) => drop(self.menus.insert(player, menu)),
            None => drop(self.menus.remove(&player)),
        }
    }

    pub fn in_menu(&self, player: u128, slot: usize) -> Option<Spot> {
        *self.menus.get(&player)?.1.get(slot)?
    }

    pub fn clicked(&mut self, click: &Click) {
        match *click {
            Click::Swap(a, b) => self.swapped(a, b),
            Click::Copied(spot) => self.tracks.retain(|_, track| track.spot != spot),
            Click::Nothing => {}
        }
    }

    pub fn swapped(&mut self, a: Spot, b: Spot) {
        for track in self.tracks.values_mut() {
            let to = if track.spot == a {
                b
            } else if track.spot == b {
                a
            } else {
                continue;
            };
            track.before = Some(std::mem::replace(&mut track.spot, to));
        }
    }

    /// `player` dies and drops everything.
    pub fn falls(&mut self, host: &mut dyn ServerHost, player: u128) {
        let theirs = |spot: Spot| matches!(spot, Spot::Slot { player: other, .. } if other == player);
        for (&id, track) in self.tracks.iter().filter(|(_, track)| theirs(track.spot)) {
            if let Seen::Item(stack) = track.spot.see(host) {
                self.falling.push((id, Some(stack)));
            }
        }
    }

    /// `player` leaves the game. What is on their pointer falls a moment later, and stays the same item. The game never says what is on
    /// the pointer of someone who only has their own pockets open.
    pub fn leaves(&mut self, player: u128) {
        let pointer = self.tracks.iter().filter(|(_, track)| track.spot == Spot::Pointer { player });
        self.falling.extend(pointer.map(|(&id, _)| (id, None)));
        self.forget(player);
    }

    /// The search goes on, but nothing that `player` has hears of it any more.
    fn forget(&mut self, player: u128) {
        let theirs = |spot: Spot| match spot {
            Spot::Slot { player: other, .. } | Spot::Pointer { player: other } | Spot::Ender { player: other, .. } => {
                other == player
            }
            _ => false,
        };
        for track in self.tracks.values_mut().filter(|track| theirs(track.spot)) {
            *track = Track { spot: Spot::Gone, before: None };
        }
        self.menus.remove(&player);
    }

    pub fn is_falling(&self) -> bool {
        !self.falling.is_empty()
    }

    /// An item came into the world. Says whether it is one of those that fell.
    pub fn fell(&mut self, item: ItemEntityRef, stack: &ItemStack) {
        let searches = parts::state(stack) == Some(parts::SEARCHING);
        while let Some(at) = self.falling.iter().position(|(_, fallen)| fallen.as_ref().map_or(searches, |fallen| fallen == stack))
        {
            let (id, _) = self.falling.remove(at);
            if let Some(track) = self.tracks.get_mut(&id) {
                *track = Track { spot: Spot::Dropped(item), before: None };
            }
        }
    }

    /// At the end of a tick: what nobody came for gets older.
    pub fn grow_old(&mut self) {
        self.falling.clear();
        self.waiting.retain_mut(|waiting| {
            waiting.ticks += 1;
            waiting.ticks < PATIENCE
        });
    }
}

/// Looks whether the compasses in this part of the server still are where they should be, and hands over what waits for them.
/// The lock is never held while the game is asked something: it may ask the mod something in turn.
pub fn look(carried: &Mutex<Carried>, host: &mut dyn ServerHost, compass: ItemKey) {
    let lock = || carried.lock().unwrap_or_else(PoisonError::into_inner);
    let tracks: Vec<(Id, Track)> = lock().tracks.iter().map(|(id, track)| (*id, *track)).collect();
    let is_there = |host: &mut dyn ServerHost, spot: Spot| match spot.see(host) {
        Seen::Elsewhere => None,
        Seen::Empty => Some(false),
        // Another compass in its place, such as from a command, isn't the one that searches.
        Seen::Item(stack) => Some(stack.item() == compass && parts::state(&stack) == Some(parts::SEARCHING)),
    };
    for (id, track) in tracks {
        let Some(there) = is_there(host, track.spot) else {
            continue;
        };
        // The move didn't happen: another mod or the game refused it.
        let back = track.before.filter(|before| !there && is_there(host, *before) == Some(true));
        let spot = if there { Some(track.spot) } else { back };
        let mut now = lock();
        if now.tracks.get(&id) != Some(&track) {
            continue;
        }
        let Some(spot) = spot else {
            now.tracks.remove(&id);
            continue;
        };
        now.tracks.insert(id, Track { spot, before: None });
        let (due, later) = std::mem::take(&mut now.waiting).into_iter().partition(|waiting| waiting.id == id);
        now.waiting = later;
        drop(now);
        for waiting in due {
            spot.edit(host, |stack| parts::change(stack, &waiting.change));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: u128 = 7;
    const fn slot(slot: i32) -> Spot {
        Spot::Slot { player: ME, slot }
    }
    const POINTER: Spot = Spot::Pointer { player: ME };

    fn click(at: i32, button: i32, mode: i32, slot_is_empty: bool, pointer_is_empty: bool) -> Click {
        Before { player: ME, slot: Some(slot(at)), button, mode, slot_is_empty, pointer_is_empty }.does()
    }

    #[test]
    fn only_some_clicks_take_the_item_itself_along() {
        assert_eq!(click(12, 3, 2, false, true), Click::Swap(slot(12), slot(3)));
        assert_eq!(click(12, 40, 2, true, true), Click::Swap(slot(12), slot(OFF_HAND)));
        assert_eq!(click(12, 0, 0, false, true), Click::Copied(slot(12)));
        assert_eq!(click(12, 0, 0, true, false), Click::Copied(POINTER));
        assert_eq!(click(12, 1, 0, false, false), Click::Swap(slot(12), POINTER));
        for mode in [1, 3, 4, 5, 6] {
            assert_eq!(click(12, 0, mode, false, true), Click::Nothing);
        }
        assert_eq!(
            Before { player: ME, slot: None, button: 0, mode: 2, slot_is_empty: false, pointer_is_empty: true }.does(),
            Click::Nothing
        );
    }

    #[test]
    fn a_later_search_takes_the_compass() {
        let mut carried = Carried::default();
        carried.begin(1, slot(0));
        carried.begin(2, slot(5));
        assert!(!carried.is_replaced(1));
        carried.begin(3, slot(0));
        assert!(carried.is_replaced(1) && !carried.is_replaced(2) && !carried.is_replaced(3));
    }

    #[test]
    fn a_compass_is_followed_and_lost() {
        let mut carried = Carried::default();
        carried.begin(1, slot(0));
        carried.begin(2, slot(5));
        carried.swapped(slot(0), slot(5));
        assert_eq!((carried.tracks[&1].spot, carried.tracks[&2].spot), (slot(5), slot(0)));
        assert_eq!(carried.tracks[&1].before, Some(slot(0)));
        carried.clicked(&Click::Swap(slot(5), POINTER));
        assert_eq!(carried.tracks[&1].spot, POINTER);
        carried.clicked(&Click::Copied(POINTER));
        assert!(!carried.holds(1) && carried.holds(2));
        carried.change(1, Change::Radius(500));
        assert!(carried.waiting.is_empty());
    }

    #[test]
    fn who_leaves_takes_the_compass_out_of_reach() {
        let mut carried = Carried::default();
        carried.begin(1, slot(0));
        carried.begin(2, Spot::Slot { player: ME + 1, slot: 0 });
        carried.begin(3, Spot::Ender { player: ME, slot: 4 });
        carried.begin(4, POINTER);
        carried.leaves(ME);
        assert_eq!([1, 2, 3, 4].map(|id| carried.tracks[&id].spot == Spot::Gone), [true, false, true, true]);
        assert_eq!(carried.falling, [(4, None)]);
        // The search itself ends as any other.
        assert!(carried.holds(1));
    }

    #[test]
    fn a_new_search_silences_what_the_one_before_had_to_say() {
        let mut carried = Carried::default();
        carried.begin(1, slot(0));
        carried.begin(2, slot(1));
        carried.change(1, Change::Radius(500));
        carried.change(2, Change::Radius(750));
        carried.begin(3, slot(0));
        assert_eq!(carried.waiting.iter().map(|waiting| waiting.id).collect::<Vec<_>>(), [2]);
        carried.keep(&HashSet::from([3]));
        assert!(!carried.holds(1) && carried.holds(2) && carried.holds(3));
    }

    #[test]
    fn a_menus_slots_are_the_players_own() {
        assert_eq!([5, 8, 9, 36, 44, 45].map(own_slot), [103, 100, 9, 0, 8, OFF_HAND].map(Some));
        assert_eq!([0, 4, 46].map(own_slot), [None; 3]);
        let of = |index| spot(ME, MenuSlotBacking::Player(index));
        assert_eq!([of(0), of(35), of(36), of(39), of(40)], [0, 35, 100, 103, OFF_HAND].map(|at| Some(slot(at))));
        assert_eq!(spot(ME, MenuSlotBacking::Ender(3)), Some(Spot::Ender { player: ME, slot: 3 }));
        assert_eq!(spot(ME, MenuSlotBacking::CraftResult), None);
    }
}
