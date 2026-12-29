// The mod's searches over the level's dropped items, called by the mixins beside this file.
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use ::mod_getittogetherdrops::merge::{self, Cause, Drop, LIFETIME, Stacks};
use ::mod_getittogetherdrops::{Rule, settings};

use super::super::Game;
use horizon_client::entities::ItemEntity;

const UNKNOWN: u32 = u32::MAX;

/// The level's dropped items, answering what a pass asks of them.
struct Items<'a, 'g> {
    game: &'a Game<'g>,
    items: &'a [ItemEntity],
    limits: Vec<Cell<u32>>,
    /// What [`FILED`] held.
    filed: Vec<(u32, u64)>,
}

impl Stacks for Items<'_, '_> {
    type Order = ((i32, u32, u32), u64);

    fn limit(&self, i: usize) -> u32 {
        if self.limits[i].get() == UNKNOWN {
            let item = &self.items[i];
            // A quarantined stack stays as it is, as in the game's own merge. So does one a mod
            // has removed already.
            let removed = super::super::commands::Target::Item(item.id);
            let kept = self.game.quarantine_holds(&item.stack)
                || self.game.persist.removals.contains(&removed);
            self.limits[i].set(if kept {
                0
            } else {
                self.game.stack_max_size(&item.stack).max(1)
            });
        }
        self.limits[i].get()
    }

    fn alike(&self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.items[i], &self.items[j]);
        (Arc::ptr_eq(&a.stack.item, &b.stack.item) || a.stack.item == b.stack.item)
            && a.stack.damage == b.stack.damage
            && a.target == b.target
    }

    fn same(&self, i: usize, j: usize) -> bool {
        self.items[i].stack.same_item_same_components(&self.items[j].stack)
    }

    fn order(&self, i: usize, waiting: bool) -> Self::Order {
        use super::super::entity_sections::section_order;
        let item = &self.items[i];
        let now = section_order(item.position);
        if waiting {
            let before = section_order(item.previous);
            if before != now {
                let filed = self.filed.binary_search_by_key(&item.id, |&(id, _)| id);
                return (before, filed.map_or(item.section_order, |at| self.filed[at].1));
            }
        }
        (now, item.section_order)
    }
}

/// Merges the items `due` picks with their neighbours. `ticked` says which items have had their
/// turn in this tick.
fn search(
    game: &mut Game<'_>,
    cause: Cause,
    due: impl Fn(&Game<'_>, &ItemEntity) -> bool,
    ticked: impl Fn(&ItemEntity) -> bool,
) {
    let settings = settings::get();
    // At the vanilla settings the game's own search does it. A guest only shows the host's items.
    if settings.is_vanilla() || game.remote.is_some() || game.dropped.len() < 2 {
        return;
    }
    let tags = &game.items().item_tags;
    let wide = |item: &ItemEntity| {
        let in_tag = |tag: &str| tags.get(tag).is_some_and(|items| items.contains(&*item.stack.item));
        ::mod_getittogetherdrops::rule(in_tag) == Rule::Wide
    };
    let searching: Vec<usize> = (game.dropped.iter().enumerate())
        .filter(|(_, item)| due(game, item) && wide(item))
        .map(|(i, _)| i)
        .collect();
    if searching.is_empty() {
        return;
    }
    let (ready, filed) = match cause {
        Cause::Tick => (READY.take(), FILED.take()),
        Cause::LastTick | Cause::Teleport => (Vec::new(), Vec::new()),
    };
    let mut items = game.dropped.lift();
    let mut drops: Vec<Drop> = items
        .iter()
        .map(|item| {
            let bounds = item.bounds();
            let (min, max) = (bounds.min_position(), bounds.max_position());
            let (now, before) = (item.position, item.previous);
            Drop {
                min: [min.x, min.y, min.z],
                max: [max.x, max.y, max.z],
                moved: [now.x - before.x, now.y - before.y, now.z - before.z],
                count: item.stack.count,
                age: item.age,
                pickup_delay: item.pickup_delay,
                just_ready: ready.binary_search(&item.id).is_ok(),
                ticked: ticked(item),
            }
        })
        .collect();
    let stacks = Items {
        game,
        items: &items,
        limits: vec![Cell::new(UNKNOWN); items.len()],
        filed,
    };
    merge::merge(&mut drops, &searching, settings, cause, &stacks);
    let mut used_up = false;
    for (i, drop) in drops.iter().enumerate() {
        let item = &items[i];
        if (drop.count, drop.age, drop.pickup_delay)
            == (item.stack.count, item.age, item.pickup_delay)
        {
            continue;
        }
        let item = &mut items[i];
        item.stack.count = drop.count;
        item.age = drop.age;
        item.pickup_delay = drop.pickup_delay;
        if drop.count == 0 {
            used_up = true;
            let reason = mod_api::LeaveReason::Discarded;
            game.note_leave(item.id, reason, Some(&item.stack));
        }
    }
    if used_up {
        let mut kept = drops.iter().map(|drop| drop.count > 0);
        items.retain(|_| kept.next().unwrap_or(true));
    }
    game.put_back_dropped(items);
}

thread_local! {
    /// The items, by id and sorted, whose pickup delay runs out in the tick now running.
    static READY: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    /// Every item, by id and sorted, with its `section_order` before the tick now running. One
    /// that enters another section gets a new number, but until its turn comes, the others find it
    /// under this one.
    static FILED: RefCell<Vec<(u32, u64)>> = const { RefCell::new(Vec::new()) };
}

/// Before the items tick, for the three things only seen there.
pub(in crate::game) fn before_the_tick(game: &mut Game<'_>) {
    READY.with_borrow_mut(Vec::clear);
    FILED.with_borrow_mut(Vec::clear);
    before_the_last_tick(game);
    if settings::get().is_vanilla() || game.remote.is_some() || game.dropped.len() < 2 {
        return;
    }
    FILED.with_borrow_mut(|filed| {
        filed.extend(game.dropped.iter().map(|item| (item.id, item.section_order)));
        filed.sort_unstable();
    });
    READY.with_borrow_mut(|ready| {
        let due = game.dropped.iter().filter(|item| item.pickup_delay == 1);
        ready.extend(due.map(|item| item.id));
        ready.sort_unstable();
    });
}

/// An item about to expire merges now if it can, since the tick removes it.
fn before_the_last_tick(game: &mut Game<'_>) {
    if !game.dropped.iter().any(|item| item.age == LIFETIME - 1) {
        return;
    }
    let ticking = game.entity_ticking_area();
    let due = |game: &Game<'_>, item: &ItemEntity| {
        let (at, by) = (item.position, item.velocity);
        merge::searches(
            item.ticks.wrapping_add(1),
            [at.x, at.y, at.z],
            [at.x + by.x, at.y + by.y, at.z + by.z],
        )
            && !game.joined_during_entity_pass(item.id)
            && ticking(at.x.floor() as i32, at.z.floor() as i32)
    };
    search(game, Cause::LastTick, due, |_| false);
}

/// After the items' tick. `ticked` holds the items that had their turn and are still there.
pub(in crate::game) fn after_the_tick<T>(
    game: &mut Game<'_>,
    ticked: &horizon_client::fast_hash::FxHashMap<u32, T>,
) {
    let due = |_: &Game<'_>, item: &ItemEntity| {
        let (before, now) = (item.previous, item.position);
        merge::searches(
            item.ticks,
            [before.x, before.y, before.z],
            [now.x, now.y, now.z],
        ) && ticked.contains_key(&item.id)
    };
    search(game, Cause::Tick, due, |item| ticked.contains_key(&item.id));
}

/// An item was teleported, by a portal, a gateway or a command: it searches at once. Where another
/// region holds the ground it now stands on, that region has it search as it takes the item in.
pub(in crate::game) fn after_a_teleport(game: &mut Game<'_>, id: u32) {
    let Some(at) = game.dropped.iter().find(|item| item.id == id).map(|item| item.position) else {
        return;
    };
    let chunk = ((at.x.floor() as i32) >> 4, (at.z.floor() as i32) >> 4);
    if game.regions.tasks.owner(game.dim, chunk) == game.queue_id() {
        search_for(game, id);
    } else {
        let now = game.regions.tasks.now();
        let mut sent = SENT.lock().unwrap_or_else(PoisonError::into_inner);
        sent.push((id, now));
        ANY_SENT.store(true, Ordering::Release);
    }
}

/// Something was moved within its level, and everything riding it along with it. Each item among them searches at once,
/// riders before what carries them.
pub(in crate::game) fn after_a_ride(game: &mut Game<'_>, target: super::super::commands::Target) {
    let Some(root) = super::super::native_entities::target_id(target) else {
        return;
    };
    if game.dropped.is_empty() {
        return;
    }
    let tree = game.passenger_tree(root);
    let mut left: Vec<(u32, bool)> = vec![(root, false)];
    while let Some((id, riders_done)) = left.pop() {
        if riders_done {
            after_a_teleport(game, id);
            continue;
        }
        left.push((id, true));
        // The first to board is the last one put here, so its turn is first.
        let riders = tree.iter().rev().filter(|&&rider| rider != root);
        let riders = riders.filter(|&&rider| game.passenger_object_vehicle(rider) == Some(id));
        left.extend(riders.map(|&rider| (rider, false)));
    }
}

fn search_for(game: &mut Game<'_>, id: u32) {
    search(game, Cause::Teleport, |_, item| item.id == id, |_| false);
}

/// The items teleported to another region's ground, by id, with the tick that was in. Ids are the
/// same in every region.
static SENT: Mutex<Vec<(u32, u64)>> = Mutex::new(Vec::new());
/// Whether `SENT` holds any, so that a tick with none takes no lock.
static ANY_SENT: AtomicBool = AtomicBool::new(false);
/// How many ticks a region has to take an item in. It takes one or two; ground nobody holds never does.
const HANDOVER: u64 = 20;

/// This region may just have taken in items from another: the teleported ones search now.
pub(in crate::game) fn taken_in(game: &mut Game<'_>) {
    if !ANY_SENT.load(Ordering::Acquire) {
        return;
    }
    let now = game.regions.tasks.now();
    let mut here = Vec::new();
    {
        let mut sent = SENT.lock().unwrap_or_else(PoisonError::into_inner);
        sent.retain(|&(id, since)| {
            let landed = game.dropped.iter().any(|item| {
                let chunk = |at: f64| (at.floor() as i32) >> 4;
                let at = item.position;
                item.id == id && game.world.chunks.contains_key(&(chunk(at.x), chunk(at.z)))
            });
            if landed {
                here.push(id);
            }
            !landed && now.saturating_sub(since) < HANDOVER
        });
        ANY_SENT.store(!sent.is_empty(), Ordering::Release);
    }
    for id in here {
        search_for(game, id);
    }
}

thread_local! {
    /// The UUIDs of the items on their way into a level, riders before what carries them. They
    /// land within the call that sent them, on one thread.
    static ARRIVING: RefCell<Vec<[i32; 4]>> = const { RefCell::new(Vec::new()) };
}

/// `tag` and its riders are about to join a level they teleported to.
pub(in crate::game) fn arriving(tag: &horizon_core::nbt::Tag) {
    ARRIVING.with_borrow_mut(|arriving| {
        arriving.clear();
        collect_items(tag, arriving);
    });
}

fn collect_items(tag: &horizon_core::nbt::Tag, items: &mut Vec<[i32; 4]>) {
    use horizon_client::entity_nbt;
    if let Some(horizon_core::nbt::Tag::List(riders)) = tag.get("Passengers") {
        riders.iter().for_each(|rider| collect_items(rider, items));
    }
    if entity_nbt::kind(tag).as_deref() == Some("minecraft:item") {
        items.extend(entity_nbt::uuid(tag));
    }
}

/// Whatever teleported to the level in place has joined it. An item searches at once.
pub(in crate::game) fn arrived(game: &mut Game<'_>) {
    for uuid in ARRIVING.take() {
        let uuid = horizon_client::lan::playerdata::ints_uuid(uuid);
        if let Some(item) = game.entity_by_uuid(mod_api::EntityUuid(uuid)) {
            after_a_teleport(game, item.id());
        }
    }
}

/// A command has moved something to `destination`, which isn't the level in place.
pub(in crate::game) fn arrived_in(game: &mut Game<'_>, destination: super::super::Dim) {
    if ARRIVING.with_borrow(Vec::is_empty) {
        return;
    }
    let source = game.dim;
    if game.enter_level(destination).is_ok() {
        arrived(game);
        if let Err(error) = game.enter_level(source) {
            eprintln!("[getittogetherdrops] couldn't go back to the command's level: {error}");
        }
    }
}
