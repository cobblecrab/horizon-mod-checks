//! The searches that run on the server, and the compasses that hear from them (`NaturesCompassItem`, `WorldWorkerManager`).
//!
//! `clicked`, `swapped_hands`, `died` and `joined` are from our own Explorer's Compass (960291d7).
use crate::biomes::{Biome, Blacklist, Levels, News};
use crate::carried::{self, Before, Carried, Click, Id, Spot};
use crate::ground::{self, Dimensions};
use crate::parts::{self, BIOME_ID, Change, Outcome, PREV_POS};
use crate::search::{Search, Tell};
use crate::{ID, settings, teleport, turns};
use mod_api::{ContainerClickEvent, ItemEntityRef, ItemKey, PackType, PlayerRef, ServerHost};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

const HIDDEN: &str = "c:hidden_from_locator_selection";
const BIOMES: &str = "minecraft:worldgen/biome";

/// A `Mutex` of ours is never of no use: what a panic left behind is still whole.
pub trait Held<T> {
    fn write(&self) -> MutexGuard<'_, T>;
}

impl<T> Held<T> for Mutex<T> {
    fn write(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The original stops with an error in the log where a setting can't be used.
fn refuse(what: &str) {
    say!("[naturescompass] {what}");
}

struct Hunt {
    id: Id,
    /// Another search began, or a compass was emptied. With `[regions]` on that can happen while this one is at work.
    stop: Arc<AtomicBool>,
    /// Whether it knows that it was stopped.
    stopped: bool,
    search: Search,
}

impl turns::Work for Hunt {
    fn has_work(&self) -> bool {
        self.search.has_work()
    }
    fn do_work(&mut self) -> bool {
        // Read by another name: the checks put a pause at every `self.stop`, and this is asked thousands of times in a tick.
        let stop = &self.stop;
        if !self.stopped && !self.search.finished() && stop.load(Ordering::Relaxed) {
            self.stopped = true;
            self.search.stop();
        }
        self.search.do_work()
    }
}

/// The one search that can still be stopped.
struct Current {
    id: Id,
    stop: Arc<AtomicBool>,
}

pub struct Hunts {
    running: Mutex<Vec<Hunt>>,
    /// The one search a compass can stop: there is only one for all players, as in the original.
    current: Mutex<Option<Current>>,
    carried: Mutex<Carried>,
    /// Whether there is anything to look after. Most of the time there isn't.
    busy: AtomicBool,
    last: AtomicU64,
    tick_start: Mutex<Instant>,
    /// Each biome's tags, until the data packs change.
    tags: Mutex<Option<Arc<Tags>>>,
}

#[derive(Default)]
struct Tags {
    hidden: Vec<String>,
    kinds: HashMap<String, Vec<String>>,
}

impl Default for Hunts {
    fn default() -> Self {
        Self {
            running: Mutex::default(),
            current: Mutex::default(),
            carried: Mutex::default(),
            busy: AtomicBool::new(false),
            last: AtomicU64::new(0),
            tick_start: Mutex::new(Instant::now()),
            tags: Mutex::default(),
        }
    }
}

impl Hunts {
    pub fn forget_tags(&self) {
        *self.tags.write() = None;
    }

    /// A world opens or closes.
    pub fn clear(&self) {
        self.running.write().clear();
        *self.carried.write() = Carried::default();
        self.busy.store(false, Ordering::Relaxed);
        ground::forget();
        *self.current.write() = None;
        self.forget_tags();
    }

    fn tags(&self, host: &dyn ServerHost) -> Arc<Tags> {
        let kept = self.tags.write().clone();
        kept.unwrap_or_else(|| Arc::new(Self::read_tags(host)))
    }

    fn read_tags(host: &dyn ServerHost) -> Tags {
        let names = host.list_resources(PackType::ServerData, "tags/worldgen/biome", ".json").into_iter().filter_map(|file| {
            let (space, path) = (file.namespace(), file.path());
            let path = path.strip_prefix("tags/worldgen/biome/").unwrap_or(path);
            Some(format!("{space}:{}", path.strip_suffix(".json")?))
        });
        let names: Vec<String> =
            names.filter(|name| name == HIDDEN || name.split(':').nth(1).is_some_and(|path| path.starts_with("is_"))).collect();
        let mut tags = Tags::default();
        for biome in host.registry_entries(BIOMES).unwrap_or_default() {
            let Some(entry) = host.registry_entry(BIOMES, &biome.to_string()) else {
                continue;
            };
            let of: Vec<String> =
                names.iter().filter(|name| host.registry_entry_in_tag(&entry, name) == Some(true)).cloned().collect();
            if of.iter().any(|name| name == HIDDEN) {
                tags.hidden.push(biome.to_string());
            }
            tags.kinds.insert(biome.to_string(), of.into_iter().filter(|name| name != HIDDEN).collect());
        }
        tags
    }

    /// What a player who opens the list gets to hear (`NaturesCompassItem.use`). None when a setting can't be used.
    pub fn news(&self, host: &mut dyn ServerHost, player: PlayerRef) -> Option<News> {
        let settings = settings::common();
        let can_teleport = settings.allow_teleport && teleport::may(host, player);
        let blacklist = Blacklist::new(settings.biome_blacklist.as_ref().map_err(|e| refuse(&e.told())).ok()?)?;
        let levels =
            Levels::new(settings.default_xp_levels, settings.per_biome_xp_levels.as_ref().map_err(|e| refuse(&e.told())).ok()?)?;
        let tags = self.tags(host);
        let dimensions = player.level(host).map_or_else(Dimensions::default, |level| ground::dimensions(host, level));
        let biomes = host.registry_entries(BIOMES)?.into_iter().map(|id| id.to_string());
        let biomes = biomes.filter(|id| !blacklist.holds(id) && !tags.hidden.contains(id)).map(|id| Biome {
            dimensions: dimensions
                .iter()
                .filter(|(_, biomes)| biomes.contains(&id))
                .map(|(dimension, _)| dimension.clone())
                .collect(),
            levels: levels.of(&id),
            tags: tags.kinds.get(&id).cloned().unwrap_or_default(),
            id,
        });
        Some(News {
            can_teleport,
            max_next_searches: settings.max_next_searches,
            infinite_xp: player.has_infinite_materials(host).unwrap_or(false),
            biomes: biomes.collect(),
        })
    }

    /// The player used the compass while crouching.
    pub fn empty(&self, host: &mut dyn ServerHost, spot: Spot) {
        self.stop(None);
        self.carried.write().hush(spot);
        spot.edit(host, parts::empty);
    }

    /// Stops the search there is, if any. `next` takes its place.
    fn stop(&self, next: Option<Current>) {
        let last = std::mem::replace(&mut *self.current.write(), next);
        if let Some(last) = last {
            last.stop.store(true, Ordering::Relaxed);
        }
    }

    /// `searchForBiome`, or `searchForNextBiome` when no biome is asked for.
    pub fn search(&self, host: &mut dyn ServerHost, player: PlayerRef, compass: ItemKey, asked: Option<(String, [i32; 3])>) {
        let settings = settings::common();
        let Some((spot, stack)) = carried::held(host, player.uuid(), compass) else {
            return;
        };
        if parts::broken(&stack, settings.compass_durability) {
            return;
        }
        let (biome, start, before) = match asked {
            Some((biome, start)) => (biome, start, Vec::new()),
            None => {
                let kept = stack.get(&BIOME_ID).zip(stack.get(&PREV_POS)).zip(player.entity().block_position(host));
                let Some(((biome, before), start)) = kept else {
                    return;
                };
                (biome, start, before)
            }
        };
        let Some(ground) = player.level(host).and_then(|level| ground::ground(host, level)) else {
            refuse("the game doesn't say where its biomes are");
            return;
        };
        spot.edit(host, |stack| parts::searching(stack, &biome));
        {
            // The end of the tick can be at work meanwhile. It has to find all of this, or nothing yet.
            let mut running = self.running.write();
            let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
            let stop = Arc::new(AtomicBool::new(false));
            self.stop(Some(Current { id, stop: stop.clone() }));
            self.carried.write().begin(id, spot);
            self.busy.store(true, Ordering::Relaxed);
            let search = Search::new(ground, biome.clone(), start, before, &settings);
            let mut hunt = Hunt { id, stop, stopped: false, search };
            self.listen(&mut hunt);
            if !hunt.search.finished() {
                running.push(hunt);
            }
        }
        // `giveExperienceLevels`.
        let levels = settings.per_biome_xp_levels.as_ref().map_err(|e| refuse(&e.told())).ok();
        let levels = levels.and_then(|own| Levels::new(settings.default_xp_levels, own)).map_or(0, |levels| levels.of(&biome));
        if levels > 0 && player.has_infinite_materials(host) != Some(true) {
            player.give_levels(host, -levels);
        }
        self.look(host, compass);
    }

    pub fn tick_starts(&self, host: &dyn ServerHost) {
        *self.tick_start.write() = Instant::now();
        // A region doesn't see the files of the world's own data packs. Here all of them are there.
        let known = self.tags.write().is_some();
        if !known {
            let tags = Arc::new(Self::read_tags(host));
            *self.tags.write() = Some(tags);
        }
    }

    /// At the end of a tick. With `[regions]` on, players can still ask for something meanwhile.
    pub fn tick_ends(&self, host: &mut dyn ServerHost, compass: ItemKey) {
        if !self.busy.load(Ordering::Relaxed) {
            return;
        }
        let time = turns::time_left(self.tick_start.write().elapsed());
        let mut running = std::mem::take(&mut *self.running.write());
        let mut done = Vec::new();
        turns::take_turns(&mut running, time, |hunt| done.push(hunt));
        for hunt in done.iter_mut().chain(&mut running) {
            self.listen(hunt);
        }
        {
            let mut now = self.running.write();
            running.append(&mut now);
            self.carried.write().keep(&running.iter().map(|hunt| hunt.id).collect());
            *now = running;
        }
        self.look(host, compass);
        let running = self.running.write();
        let mut carried = self.carried.write();
        carried.grow_old();
        if running.is_empty() && carried.is_empty() {
            self.busy.store(false, Ordering::Relaxed);
        }
    }

    /// Hands the compasses in this part of the server what their search had to say.
    pub fn look(&self, host: &mut dyn ServerHost, compass: ItemKey) {
        if self.busy.load(Ordering::Relaxed) {
            carried::look(&self.carried, host, compass);
            self.know_menus(host);
        }
    }

    /// Works out what the compass should say.
    fn listen(&self, hunt: &mut Hunt) {
        let settings = settings::common();
        let tells = std::mem::take(&mut hunt.search.tells);
        // It ended while the same compass began a new search: too late.
        if !hunt.stopped && self.carried.write().is_replaced(hunt.id) {
            return;
        }
        for tell in tells {
            let change = match tell {
                Tell::Radius(radius) => Change::Radius(radius),
                Tell::Ended(outcome) => {
                    let coordinates = matches!(outcome, Outcome::Found { .. }) && settings.display_coordinates;
                    if self.carried.write().holds(hunt.id) {
                        // `worker = null`, whichever search that is by now.
                        let mut current = self.current.write();
                        if hunt.stopped || current.as_ref().is_some_and(|current| current.id == hunt.id) {
                            *current = None;
                        }
                    } else if let Outcome::Found { .. } = outcome {
                        say!("[{ID}] BiomeSearchWorker {}: Invalid compass after search", hunt.search.id);
                    } else {
                        say!("[{ID}] Invalid compass after search");
                    }
                    Change::Ended {
                        biome: hunt.search.biome().to_owned(),
                        outcome,
                        coordinates,
                        durability: settings.compass_durability,
                    }
                }
            };
            self.carried.write().change(hunt.id, change);
        }
    }

    /// Which slot of an open menu shows what. The game can't say it during the player's own turn, and a click is one. So this is
    /// asked at the end of the tick, and a player's click can only come after that: they have to hear of the menu first.
    fn know_menus(&self, host: &dyn ServerHost) {
        for player in host.players().server_players() {
            let id = player.uuid();
            let Some(menu) = player.container_menu(host) else {
                continue;
            };
            // Their own pockets are always the same.
            let menu = (menu.container_id(host) != Some(0)).then_some(menu);
            if self.carried.write().menu(id) == menu {
                continue;
            }
            let slots = menu.map(|menu| {
                let slots = 0..menu.slot_count(host).unwrap_or(0);
                (menu, slots.map(|slot| menu.slot_backing(host, slot).and_then(|backing| carried::spot(id, backing))).collect())
            });
            self.carried.write().knows(id, slots);
        }
    }

    /// A player clicks in a menu.
    pub fn clicked(&self, host: &mut dyn ServerHost, event: &ContainerClickEvent<'_>) {
        let Ok(slot) = usize::try_from(event.slot) else {
            return;
        };
        if !self.busy.load(Ordering::Relaxed) || !matches!(event.mode, 0 | 2) {
            return;
        }
        let slot = match event.window {
            0 => carried::own_slot(event.slot).map(|slot| Spot::Slot { player: event.player, slot }),
            _ => self.carried.write().in_menu(event.player, slot),
        };
        let before = Before {
            player: event.player,
            slot,
            button: event.button,
            mode: event.mode,
            slot_is_empty: slot.is_some_and(|slot| slot.is_empty(host)),
            pointer_is_empty: event.carried.is_none(),
        };
        self.carried.write().clicked(&before.does());
    }

    /// A player swaps what is in their hands.
    pub fn swapped_hands(&self, host: &dyn ServerHost, player: u128) {
        if !self.busy.load(Ordering::Relaxed) {
            return;
        }
        let Some(selected) = host.player(player).and_then(|player| player.selected_slot(host)) else {
            return;
        };
        let hands = [selected as i32, carried::OFF_HAND].map(|slot| Spot::Slot { player, slot });
        self.carried.write().swapped(hands[0], hands[1]);
    }

    /// The creative inventory sends a new item for a slot.
    pub fn replaced(&self, player: u128, slot: i32) {
        self.carried.write().clicked(&Click::Copied(Spot::Slot { player, slot }));
    }

    /// A player dies. What they have is still with them, and falls a moment later.
    pub fn died(&self, host: &mut dyn ServerHost, entity: u32) {
        if self.busy.load(Ordering::Relaxed)
            && let Some(player) = host.players().server_players().into_iter().find(|player| player.entity().id() == entity)
        {
            self.carried.write().falls(host, player.uuid());
        }
    }

    /// A player leaves the game.
    pub fn leaves(&self, player: u128) {
        if self.busy.load(Ordering::Relaxed) {
            self.carried.write().leaves(player);
        }
    }

    /// Something came into the world.
    pub fn joined(&self, host: &dyn ServerHost, find: impl FnOnce() -> Option<ItemEntityRef>) {
        if !self.busy.load(Ordering::Relaxed) || !self.carried.write().is_falling() {
            return;
        }
        let Some(item) = find() else { return };
        if let Some(stack) = item.stack(host) {
            self.carried.write().fell(item, &stack);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::tests::made;
    use std::time::Duration;

    #[test]
    fn a_new_search_stops_the_one_at_work() {
        let hunts = Hunts::default();
        let settings = crate::settings::parse_common(crate::settings::COMMON_TEXT).0;
        let stops = [1, 2].map(|id| (id, Arc::new(AtomicBool::new(false))));
        let hunt = |at: usize| {
            let search = Search::new(made(|_, _, _| false), "minecraft:forest".into(), [0, 70, 0], Vec::new(), &settings);
            Hunt { id: stops[at].0, stop: stops[at].1.clone(), stopped: false, search }
        };
        hunts.stop(Some(Current { id: 1, stop: stops[0].1.clone() }));
        // The end of the tick took the list, and only then the second begins.
        let mut at_work = vec![hunt(0)];
        hunts.stop(Some(Current { id: 2, stop: stops[1].1.clone() }));
        at_work.push(hunt(1));
        let mut done = Vec::new();
        turns::take_turns(&mut at_work, Duration::from_secs(20), |hunt| done.push((hunt.id, hunt.stopped)));
        assert_eq!(done, [(1, true), (2, false)]);
    }
}
