//! Where the compass of a running search is.
//!
//! The original writes its results to the very item the search began with, wherever that is by then. Some ways to move an
//! item in Java take the item itself along (a number key, the other hand, falling to the ground when its player dies), and
//! others make a new one and leave the old one empty (picking it up with the mouse, a shift click, throwing it). After those
//! the search doesn't find its compass any more, and what was moved keeps saying that it searches.
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use mod_api::{ENTITY_ITEMS, EntityRef, Host, HostTransaction, ITEMS, ItemEntityRef, ItemKey, ItemPlace, ItemStack, LevelRef, MenuSlotBacking, ServerHost};

use crate::compass;
use crate::search::{Change, Id};

/// The off hand, as `ItemPlace` counts.
pub const OFF_HAND: i32 = -106;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// A slot of a player, as `ItemPlace` counts them.
    Slot { player: u128, slot: i32 },
    /// The pointer in a player's open menu.
    Pointer { player: u128 },
    Block { level: LevelRef, pos: [i32; 3], slot: usize },
    Entity { entity: EntityRef, slot: usize },
    Ender { player: u128, slot: usize },
    Dropped(ItemEntityRef),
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
            Self::Ender { .. } => return None,
        })
    }

    fn see(self, host: &mut dyn ServerHost) -> Seen {
        let here = match self {
            Self::Slot { player, .. } | Self::Ender { player, .. } => is_here(host, player),
            // With regions on the game can't say what is on the pointer while only the player's own pockets are open.
            Self::Pointer { .. } => self.place(host).is_some(),
            // Not `chunk` or `position`: those answer for another dimension too, where every slot looks empty then.
            Self::Block { level, pos, .. } => level.capability(host, &ITEMS, pos, None).is_some(),
            Self::Entity { entity, .. } => entity.capability(host, &ENTITY_ITEMS, ()).is_some(),
            Self::Dropped(item) => item.stack(host).is_some(),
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

    /// Changes the item in this spot, which stays the same item.
    pub fn edit(self, host: &mut dyn ServerHost, change: impl FnOnce(&mut ItemStack)) -> bool {
        match self {
            Self::Ender { player, slot } => {
                let Seen::Item(mut stack) = self.see(host) else { return false };
                change(&mut stack);
                host.player(player).is_some_and(|player| player.set_ender_chest_slot(host, slot as u32, Some(stack)).is_ok())
            }
            Self::Dropped(item) => {
                let Some(mut stack) = item.stack(host) else { return false };
                change(&mut stack);
                matches!(item.set_stack(host, stack), Ok(true))
            }
            _ => {
                let Some(place) = self.place(host) else { return false };
                host.transaction(|host, tx| if place.edit(host, tx, change) { Ok(()) } else { Err(()) }).is_ok()
            }
        }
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
    /// Whether the search knows of it. Until then nobody may think that its search is over.
    known: bool,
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
    /// Compasses that something else took the place of. The original's search still holds the old item then, whole but nowhere, so
    /// it goes on as if nothing happened. An item that was moved away is empty instead, and there the search finds it gone.
    replaced: HashSet<Id>,
    waiting: Vec<Waiting>,
    pressed: Vec<(Pressed, u32)>,
    /// Compasses that are about to fall to the ground, with what they say, when the game can tell.
    falling: Vec<(Id, Option<ItemStack>, u32)>,
}

/// After this many ticks nobody will come for a change any more.
const PATIENCE: u32 = 200;
/// The end of the server's tick can come in the middle of a region's work. So what is only for a moment stays a second time.
const MOMENT: u32 = 2;

/// What a click does with the item itself, in the way of `AbstractContainerMenu.doClick`.
#[derive(Debug, PartialEq)]
pub enum Click {
    /// The items on both sides swap.
    Swap(Spot, Spot),
    /// The item goes on as a new one, and the old one is empty.
    Copied(Spot),
    Nothing,
}

/// A click in a menu, with what is there before it.
#[derive(Clone, Copy, Debug)]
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
        let Some(slot) = self.slot else { return Click::Nothing };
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

/// A click in the menu of a block or a mob. While the game tells of a click it doesn't tell what the menu shows, so that is
/// looked up right after.
#[derive(Clone, Copy, Debug)]
pub struct Pressed {
    pub window: i32,
    pub slot: usize,
    pub click: Before,
}

/// What the slots of a player's own inventory show, which is a menu that is always there.
pub fn own(slot: usize) -> Option<MenuSlotBacking> {
    Some(MenuSlotBacking::Player(match slot {
        5..=8 => 44 - slot,
        9..=35 => slot,
        36..=44 => slot - 36,
        45 => 40,
        _ => return None,
    }))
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
        self.tracks.contains_key(&id) || self.replaced.contains(&id)
    }

    /// Something else was put in `spot`, in the place of what was there.
    pub fn put(&mut self, spot: Spot) {
        let gone: Vec<Id> = self.tracks.iter().filter(|(_, track)| track.spot == spot).map(|(id, _)| *id).collect();
        for id in gone {
            self.lost(id, true);
        }
    }

    /// The compass isn't where it was. `replaced` says whether something else is there.
    fn lost(&mut self, id: Id, replaced: bool) {
        self.tracks.remove(&id);
        self.waiting.retain(|waiting| waiting.id != id);
        if replaced {
            self.replaced.insert(id);
        }
    }

    /// A search begins with the compass in `spot`. What an earlier one still had to say to it is too late.
    pub fn begin(&mut self, id: Id, spot: Spot) {
        self.hush(spot);
        self.tracks.insert(id, Track { spot, before: None, known: false });
    }

    /// The search has heard of its compass.
    pub fn known(&mut self, id: Id) {
        if let Some(track) = self.tracks.get_mut(&id) {
            track.known = true;
        }
    }

    /// The compass in `spot` was changed by its player.
    pub fn hush(&mut self, spot: Spot) {
        let tracks = &self.tracks;
        self.waiting.retain(|waiting| tracks.get(&waiting.id).is_some_and(|track| track.spot != spot));
    }

    pub fn change(&mut self, id: Id, change: Change) {
        if self.tracks.contains_key(&id) {
            self.waiting.push(Waiting { id, change, ticks: 0 });
        }
    }

    /// Forgets the compasses of searches that are over.
    pub fn keep(&mut self, running: &HashSet<Id>) {
        let waiting: HashSet<Id> = self.waiting.iter().map(|waiting| waiting.id).collect();
        self.tracks.retain(|id, track| !track.known || running.contains(id) || waiting.contains(id));
        self.replaced.retain(|id| running.contains(id));
    }

    pub fn clicked(&mut self, click: &Click) {
        match *click {
            Click::Swap(a, b) => self.swapped(a, b),
            Click::Copied(spot) => self.tracks.retain(|_, track| track.spot != spot),
            Click::Nothing => {}
        }
    }

    pub fn pressed(&mut self, pressed: Pressed) {
        self.pressed.push((pressed, 0));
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

    /// A player leaves the game. Who comes back has new items that only look the same, and the search still holds the old ones. What is
    /// on their pointer falls a moment later, and stays the same item.
    pub fn left(&mut self, player: u128) {
        let theirs = |spot: Spot| match spot {
            Spot::Slot { player: other, .. } | Spot::Pointer { player: other } | Spot::Ender { player: other, .. } => other == player,
            Spot::Block { .. } | Spot::Entity { .. } | Spot::Dropped(_) => false,
        };
        let gone: Vec<(Id, Spot)> = self.tracks.iter().map(|(id, track)| (*id, track.spot)).filter(|(_, spot)| theirs(*spot)).collect();
        for (id, spot) in gone {
            if spot == (Spot::Pointer { player }) {
                self.falling.push((id, None, 0));
            } else {
                self.lost(id, true);
            }
        }
    }

    pub fn is_falling(&self) -> bool {
        !self.falling.is_empty()
    }

    /// An item came into the world. Says whether it is one of those that fell.
    pub fn fell(&mut self, item: ItemEntityRef, stack: &ItemStack) {
        let is_it = |fallen: &Option<ItemStack>| fallen.as_ref().map_or_else(|| compass::state(stack) == Some(compass::SEARCHING), |fallen| fallen == stack);
        while let Some(at) = self.falling.iter().position(|(_, fallen, _)| is_it(fallen)) {
            let (id, ..) = self.falling.remove(at);
            if let Some(track) = self.tracks.get_mut(&id) {
                *track = Track { spot: Spot::Dropped(item), before: None, ..*track };
            }
        }
    }

    /// At the end of a tick: what nobody came for gets older.
    pub fn grow_old(&mut self) {
        let older = |ticks: &mut u32| {
            *ticks += 1;
            *ticks < MOMENT
        };
        self.falling.retain_mut(|(.., ticks)| older(ticks));
        self.pressed.retain_mut(|(_, ticks)| older(ticks));
        self.waiting.retain_mut(|waiting| {
            waiting.ticks += 1;
            waiting.ticks < PATIENCE
        });
    }
}

/// The player `dying` is about to drop everything. The lock is never held while the game is asked something.
pub fn falls(carried: &Mutex<Carried>, host: &mut dyn ServerHost, dying: EntityRef) {
    let lock = || carried.lock().unwrap_or_else(PoisonError::into_inner);
    let tracks: Vec<(Id, Spot)> = lock().tracks.iter().map(|(id, track)| (*id, track.spot)).collect();
    for (id, spot) in tracks {
        let Spot::Slot { player, .. } = spot else { continue };
        if host.player(player).map(|player| player.entity()) != Some(dying) {
            continue;
        }
        if let Seen::Item(stack) = spot.see(host) {
            lock().falling.push((id, Some(stack), 0));
        }
    }
}

/// Follows the clicks in menus since the last look, for the players in this part of the server.
pub fn catch_up(carried: &Mutex<Carried>, host: &dyn Host) {
    let lock = || carried.lock().unwrap_or_else(PoisonError::into_inner);
    let (mine, others) = std::mem::take(&mut lock().pressed).into_iter().partition::<Vec<_>, _>(|(pressed, _)| is_here(host, pressed.click.player));
    lock().pressed.extend(others);
    for (Pressed { window, slot, click }, _) in mine {
        let menu = host.player(click.player).and_then(|player| player.container_menu(host));
        let backing = menu.filter(|menu| menu.container_id(host) == Some(window)).and_then(|menu| menu.slot_backing(host, slot));
        let click = Before { slot: backing.and_then(|backing| spot(click.player, backing)), ..click };
        lock().clicked(&click.does());
    }
}

/// Looks whether the compasses in this part of the server still are where they should be, and hands over what waits for them.
/// The lock is never held while the game is asked something: it may ask the mod something in turn.
pub fn look(carried: &Mutex<Carried>, host: &mut dyn ServerHost, item: ItemKey) {
    catch_up(carried, host);
    let lock = || carried.lock().unwrap_or_else(PoisonError::into_inner);
    let tracks: Vec<(Id, Track)> = lock().tracks.iter().map(|(id, track)| (*id, *track)).collect();
    // One that says something else was put there in its place, by a command for example.
    let is_it = |stack: &ItemStack| stack.item() == item && compass::state(stack) == Some(compass::SEARCHING);
    let is_there = |host: &mut dyn ServerHost, spot: Spot| matches!(spot.see(host), Seen::Item(stack) if is_it(&stack));
    for (id, track) in tracks {
        let (there, replaced) = match track.spot.see(host) {
            Seen::Elsewhere => continue,
            Seen::Empty => (false, false),
            Seen::Item(stack) => (is_it(&stack), true),
        };
        // The move didn't happen: another mod or the game refused it.
        let back = track.before.filter(|before| !there && is_there(host, *before));
        let spot = if there { Some(track.spot) } else { back };
        let mut now = lock();
        if now.tracks.get(&id) != Some(&track) {
            continue;
        }
        let Some(spot) = spot else {
            now.lost(id, replaced);
            continue;
        };
        now.tracks.insert(id, Track { spot, before: None, ..track });
        let (due, later) = std::mem::take(&mut now.waiting).into_iter().partition(|waiting| waiting.id == id);
        now.waiting = later;
        drop(now);
        for waiting in due {
            spot.edit(host, |stack| compass::change(stack, &waiting.change));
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
        assert_eq!(Before { player: ME, slot: None, button: 0, mode: 2, slot_is_empty: false, pointer_is_empty: true }.does(), Click::Nothing);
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
    fn a_search_goes_on_when_something_else_takes_the_place() {
        let mut carried = Carried::default();
        carried.begin(1, slot(3));
        carried.known(1);
        carried.change(1, Change::NotFound { structure: "a:b".into(), radius: 1, samples: 1 });
        carried.put(slot(3));
        assert!(carried.holds(1) && carried.tracks.is_empty() && carried.waiting.is_empty());
        carried.change(1, Change::NotFound { structure: "a:b".into(), radius: 1, samples: 1 });
        assert!(carried.waiting.is_empty(), "nobody has it any more");
        carried.keep(&HashSet::from([1]));
        assert!(carried.holds(1));
        carried.keep(&HashSet::new());
        assert!(!carried.holds(1));
    }

    #[test]
    fn who_leaves_the_game_loses_the_search() {
        let mut carried = Carried::default();
        for (id, spot) in [(1, slot(0)), (2, Spot::Slot { player: ME + 1, slot: 0 }), (3, Spot::Ender { player: ME, slot: 4 }), (4, POINTER)] {
            carried.begin(id, spot);
        }
        carried.left(ME);
        assert_eq!([1, 2, 3, 4].map(|id| carried.tracks.contains_key(&id)), [false, true, false, true]);
        assert!(carried.is_falling());
        // The searches themselves go on.
        assert!([1, 2, 3, 4].into_iter().all(|id| carried.holds(id)));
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
        // The search doesn't know the third yet, which came while it worked.
        for id in [1, 2] {
            carried.known(id);
        }
        carried.keep(&HashSet::new());
        assert!(!carried.holds(1) && carried.holds(2) && carried.holds(3));
        carried.known(3);
        carried.keep(&HashSet::new());
        assert!(!carried.holds(3));
    }

    #[test]
    fn a_menus_slots_are_the_players_own() {
        let of = |index| spot(ME, MenuSlotBacking::Player(index));
        assert_eq!([of(0), of(35), of(36), of(39), of(40)], [0, 35, 100, 103, OFF_HAND].map(|at| Some(slot(at))));
        let own = |index| own(index).and_then(|backing| spot(ME, backing));
        assert_eq!([own(5), own(8), own(9), own(36), own(44), own(45)], [103, 100, 9, 0, 8, OFF_HAND].map(|at| Some(slot(at))));
        assert_eq!([own(0), own(4), own(46)], [None; 3]);
        assert_eq!(spot(ME, MenuSlotBacking::Ender(3)), Some(Spot::Ender { player: ME, slot: 3 }));
        assert_eq!(spot(ME, MenuSlotBacking::CraftResult), None);
    }
}
