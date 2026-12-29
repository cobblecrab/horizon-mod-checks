//! Wide merge passes over a level's dropped items, by `ItemEntity.mergeWithNeighbours`'s rules.
//!
//! The original merges as each item ticks. The game's item tick can't take the mod's code in its
//! middle, so [`merge`] runs after it and sees each item as it was at the searching item's turn:
//! items later in the list hadn't moved or aged yet.
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::settings::Settings;

/// `ItemEntity`'s lifetime in ticks; an item this old merges no more.
pub const LIFETIME: i32 = 6000;
/// The age of an item that never despawns, which never merges.
const ENDLESS: i32 = i16::MIN as i32;
/// The pickup delays Horizon counts as endless (`ItemEntity::has_infinite_pickup_delay`): an item
/// nobody can pick up never merges.
const NO_PICKUP: [i64; 2] = [i16::MAX as i64, u32::MAX as i64];
/// `ItemEntity.merge`'s cap on what one merge fills a stack to.
const MERGE_CAP: u32 = 64;
/// Up to this many box checks, looking at every item is quicker than filing them first.
const SCAN: usize = 2048;
/// The furthest an item is expected to move in one tick, for finding it from where it ended.
const STRIDE: f64 = 8.0;

/// One dropped item, as far as merging cares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// How far it moved in this tick.
    pub moved: [f64; 3],
    pub count: u32,
    pub age: i32,
    pub pickup_delay: i64,
    /// Whether its pickup delay ran out in this tick, so that it was 1 before its turn.
    pub just_ready: bool,
    /// Whether it has had its turn in this tick.
    pub ticked: bool,
}

/// What a pass asks of the stacks, by index in the list, only when it needs to know.
pub trait Stacks {
    type Order: Ord;
    /// The most the item's stack holds; 0 for one that must stay as it is.
    fn limit(&self, i: usize) -> u32;
    /// Whether two items are of one kind and for the same player: a quick check.
    fn alike(&self, i: usize, j: usize) -> bool;
    /// Whether two alike items hold equal stacks, components included.
    fn same(&self, i: usize, j: usize) -> bool;
    /// Where the item comes when the level lists its items: by section, then by when it entered
    /// that. One still `waiting` for its turn is listed where it was before this tick.
    fn order(&self, i: usize, waiting: bool) -> Self::Order;
}

impl Drop {
    /// Whether this item, `later` in the list than the searching one, had its turn still ahead.
    fn waiting(&self, later: bool) -> bool {
        self.ticked && later
    }

    /// `ItemEntity.isMergable`, but for the stack's size.
    fn open(&self, age: i32) -> bool {
        self.count > 0
            && self.age != ENDLESS
            && age < LIFETIME
            && !NO_PICKUP.contains(&self.pickup_delay)
    }

    /// Whether the coming tick is its last.
    fn expiring(&self) -> bool {
        self.age == LIFETIME - 1
    }

    fn touches(&self, min: [f64; 3], max: [f64; 3], waiting: bool) -> bool {
        (0..3).all(|axis| {
            let back = if waiting { self.moved[axis] } else { 0.0 };
            self.min[axis] - back < max[axis] && self.max[axis] - back > min[axis]
        })
    }
}

/// Whether an item that has lived `ticks` ticks looks for neighbours on this one: every
/// second tick while it changes block, every 40th while it stays in one. An item on tick 0
/// has not ticked yet.
pub fn searches(ticks: u32, previous: [f64; 3], position: [f64; 3]) -> bool {
    // Half of all items need no look at where they are.
    if ticks == 0 || !ticks.is_multiple_of(2) {
        return false;
    }
    ticks.is_multiple_of(40) || (0..3).any(|axis| previous[axis].floor() != position[axis].floor())
}

#[derive(Default)]
struct CellHasher(u64);

impl Hasher for CellHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_i32(i32::from(byte));
        }
    }
    fn write_i32(&mut self, value: i32) {
        self.0 =
            (self.0.rotate_left(5) ^ u64::from(value as u32)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

const NONE: u32 = u32::MAX;
/// From one in this many of all items in reach on, a search goes through all of them in the level's
/// order and stops when it is done, rather than collecting and sorting those in reach.
const MOST: usize = 4;

/// Every item still there, in the level's order.
struct Listed {
    items: Vec<Place>,
    /// How many items have been used up since.
    gone: usize,
}

/// An item in the level's list. One that entered another section in this tick has two places, of
/// which each search sees one.
#[derive(Clone, Copy)]
struct Place {
    item: u32,
    /// Whether it's the place of an item waiting for its turn; `None` for one that kept its place.
    waiting: Option<bool>,
}

impl Listed {
    fn new(drops: &[Drop], stacks: &impl Stacks) -> Self {
        let mut places = Vec::with_capacity(drops.len());
        for (i, drop) in drops.iter().enumerate().filter(|(_, drop)| drop.count > 0) {
            let place = |waiting| Place {
                item: i as u32,
                waiting,
            };
            let now = stacks.order(i, false);
            let before = drop.ticked.then(|| stacks.order(i, true));
            if let Some(before) = before.filter(|before| *before != now) {
                places.push((before, place(Some(true))));
                places.push((now, place(Some(false))));
            } else {
                places.push((now, place(None)));
            }
        }
        places.sort_unstable_by(|(a, x), (b, y)| a.cmp(b).then(x.item.cmp(&y.item)));
        let items = places.into_iter().map(|(_, place)| place).collect();
        Self { items, gone: 0 }
    }

    /// An item was used up. Now and then the list is cleared of those.
    fn used_up(&mut self, drops: &[Drop]) {
        self.gone += 1;
        if self.gone * 8 > self.items.len() {
            self.items
                .retain(|place| drops[place.item as usize].count > 0);
            self.gone = 0;
        }
    }
}

/// The items by column of the level, each column a chain through `next`.
struct Columns {
    size: f64,
    /// The first item of each column, and how many it has.
    heads: HashMap<(i32, i32), (u32, u32), BuildHasherDefault<CellHasher>>,
    next: Vec<u32>,
    /// How far an item's box may lie from the column of its corner.
    pad: f64,
}

impl Columns {
    fn new(drops: &[Drop], radius: f64) -> Self {
        let mut columns = Self {
            size: radius.max(2.0),
            heads: HashMap::with_capacity_and_hasher(drops.len(), Default::default()),
            next: vec![NONE; drops.len()],
            pad: 0.0,
        };
        for (i, drop) in drops.iter().enumerate() {
            for axis in [0, 2] {
                let stride = if drop.ticked {
                    drop.moved[axis].abs().min(STRIDE)
                } else {
                    0.0
                };
                columns.pad = columns.pad.max(drop.max[axis] - drop.min[axis] + stride);
            }
            let cell = (columns.at(drop.min[0]), columns.at(drop.min[2]));
            let head = columns.heads.entry(cell).or_insert((NONE, 0));
            columns.next[i] = std::mem::replace(&mut head.0, i as u32);
            head.1 += 1;
        }
        columns
    }

    fn at(&self, block: f64) -> i32 {
        (block / self.size).floor() as i32
    }

    /// The columns a box touches, each as its first item and how many it has.
    fn over(&self, min: [f64; 3], max: [f64; 3]) -> impl Iterator<Item = (u32, u32)> {
        let range = |axis: usize| self.at(min[axis] - self.pad)..=self.at(max[axis] + self.pad);
        let (xs, zs) = (range(0), range(2));
        xs.flat_map(move |x| zs.clone().map(move |z| (x, z)))
            .filter_map(|cell| self.heads.get(&cell).copied())
    }

    fn near(&self, min: [f64; 3], max: [f64; 3], mut visit: impl FnMut(usize)) {
        for (mut i, _) in self.over(min, max) {
            while i != NONE {
                visit(i as usize);
                i = self.next[i as usize];
            }
        }
    }
}

/// Why the items of a pass search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Their own tick. Only an item that could merge at all searches.
    Tick,
    /// The last tick of some items, searched for ahead of it: only what can save one of them.
    LastTick,
    /// A teleport, where nothing asks that: an item that never despawns, or that nobody can pick
    /// up, then merges too and passes that on. The original replaces the game's own check.
    Teleport,
}

/// `mergeWithNeighbours` for each of `searching` (indexes into `drops`, in list order). An item
/// left with a count of 0 is used up.
pub fn merge(
    drops: &mut [Drop],
    searching: &[usize],
    settings: Settings,
    cause: Cause,
    stacks: &impl Stacks,
) {
    let columns =
        (searching.len() * drops.len() > SCAN).then(|| Columns::new(drops, settings.radius));
    let up = if settings.check_y {
        settings.radius
    } else {
        0.0
    };
    let reach = [settings.radius, up, settings.radius];
    let mut near = Vec::new();
    let mut listed: Option<Listed> = None;
    for &i in searching {
        let me = drops[i];
        // The age counts up after the search.
        let own_age = me.age - i32::from(me.ticked);
        let limit = stacks.limit(i);
        if limit == 0 || cause != Cause::Teleport && (!me.open(own_age) || me.count >= limit) {
            continue;
        }
        let min = std::array::from_fn(|axis| me.min[axis] - reach[axis]);
        let max = std::array::from_fn(|axis| me.max[axis] + reach[axis]);
        // Whether `j` could take part. The answer stays the same for the whole search: it changes
        // no item twice.
        let fits = |drops: &[Drop], j: usize| {
            let (other, limit) = (&drops[j], stacks.limit(j));
            // Only a stack over the cap can shrink and fit later on.
            other.count < limit && (limit > MERGE_CAP || me.count + other.count <= limit)
        };
        let meets = |drops: &[Drop], j: usize| {
            let other = &drops[j];
            let waiting = other.waiting(j > i);
            j != i
                && other.open(other.age - i32::from(waiting))
                && other.touches(min, max, waiting)
                && (cause != Cause::LastTick || me.expiring() || other.expiring() && j > i)
                && stacks.alike(i, j)
        };
        // Vanilla joins two stacks only when both fit in one. True when the item is used up.
        let meet = |drops: &mut [Drop], j: usize, limit: u32| {
            if drops[i].count + drops[j].count <= limit && stacks.same(i, j) {
                join(drops, i, j, limit);
            }
            drops[i].count == 0
        };
        let many = columns.as_ref().is_some_and(|columns| {
            let reached: usize = columns
                .over(min, max)
                .map(|(_, count)| count as usize)
                .sum();
            reached * MOST > drops.len()
        });
        if many {
            let listed = listed.get_or_insert_with(|| Listed::new(drops, stacks));
            let mut used_up = 0;
            for place in &listed.items {
                let j = place.item as usize;
                if place
                    .waiting
                    .is_some_and(|waiting| waiting != drops[j].waiting(j > i))
                {
                    continue;
                }
                if drops[j].count == 0 || !fits(drops, j) || !meets(drops, j) {
                    continue;
                }
                let done = meet(drops, j, stacks.limit(j));
                used_up += usize::from(done || drops[j].count == 0);
                if done {
                    break;
                }
            }
            (0..used_up).for_each(|_| listed.used_up(drops));
            continue;
        }
        near.clear();
        let mut visit = |j: usize| {
            if meets(drops, j) && fits(drops, j) {
                near.push(j);
            }
        };
        match &columns {
            Some(columns) => columns.near(min, max, visit),
            None => (0..drops.len()).for_each(&mut visit),
        }
        if near.len() > 1 {
            near.sort_by_cached_key(|&j| stacks.order(j, drops[j].waiting(j > i)));
        }
        for &j in &near {
            if meet(drops, j, stacks.limit(j)) {
                break;
            }
        }
    }
}

/// `ItemEntity.tryToMerge` for the searching item `i` and its neighbour `j`.
fn join(drops: &mut [Drop], i: usize, j: usize, limit: u32) {
    // The smaller stack moves into the larger; the neighbour keeps its place on a tie.
    let (to, from) = if drops[j].count < drops[i].count {
        (i, j)
    } else {
        (j, i)
    };
    // Ages and delays as they were at this turn. The searching item has counted its delay down
    // but not its age up; a waiting one neither.
    let early = |k: usize| k == i && drops[k].ticked || drops[k].waiting(k > i);
    let age = |k: usize| drops[k].age - i32::from(early(k));
    let delay = |k: usize| {
        let Drop {
            pickup_delay,
            just_ready,
            ..
        } = drops[k];
        pickup_delay + i64::from((pickup_delay > 0 || just_ready) && drops[k].waiting(k > i))
    };
    let new_age = age(to).min(age(from)) + i32::from(early(to));
    let mut new_delay = delay(to).max(delay(from));
    let mut just_ready = false;
    if new_delay > 0 && drops[to].waiting(to > i) {
        new_delay -= 1;
        just_ready = new_delay == 0;
    }
    // A stack over the cap gives the excess back, as in vanilla.
    let room = i64::from(limit.min(MERGE_CAP)) - i64::from(drops[to].count);
    let moved = room.min(i64::from(drops[from].count));
    drops[to].count = (i64::from(drops[to].count) + moved) as u32;
    drops[from].count = (i64::from(drops[from].count) - moved) as u32;
    drops[to].age = new_age;
    drops[to].pickup_delay = new_delay;
    drops[to].just_ready = just_ready;
}

#[cfg(test)]
#[path = "java_model.rs"]
mod java_model;

#[cfg(test)]
mod tests {
    use super::*;

    /// Stacks known by a kind each, listed by the level from last to first when `reversed`.
    struct Kinds {
        kinds: Vec<u32>,
        limit: u32,
        equal: bool,
        reversed: bool,
    }

    impl Stacks for Kinds {
        type Order = i64;
        fn limit(&self, _: usize) -> u32 {
            self.limit
        }
        fn alike(&self, i: usize, j: usize) -> bool {
            self.kinds[i] == self.kinds[j]
        }
        fn same(&self, _: usize, _: usize) -> bool {
            self.equal
        }
        fn order(&self, i: usize, _: bool) -> i64 {
            if self.reversed { -(i as i64) } else { i as i64 }
        }
    }

    fn one_kind(drops: &[Drop]) -> Kinds {
        Kinds {
            kinds: vec![0; drops.len()],
            limit: 64,
            equal: true,
            reversed: false,
        }
    }

    fn wide(radius: f64, check_y: bool) -> Settings {
        Settings { radius, check_y }
    }

    fn drop(x: f64, y: f64, count: u32) -> Drop {
        Drop {
            min: [x - 0.125, y, -0.125],
            max: [x + 0.125, y + 0.25, 0.125],
            moved: [0.0; 3],
            count,
            age: 100,
            pickup_delay: 0,
            just_ready: false,
            ticked: true,
        }
    }

    /// Every item searches, in order.
    fn pass(drops: &mut [Drop], settings: Settings, stacks: &Kinds) {
        let all: Vec<_> = (0..drops.len()).collect();
        merge(drops, &all, settings, Cause::Tick, stacks);
    }

    fn counts(mut drops: Vec<Drop>, settings: Settings) -> Vec<u32> {
        let stacks = one_kind(&drops);
        pass(&mut drops, settings, &stacks);
        drops.iter().map(|drop| drop.count).collect()
    }

    #[test]
    fn radius_is_the_gap_between_the_items() {
        // "nan" in the settings file: Java finds nothing then.
        assert_eq!(
            counts(vec![drop(0.0, 64.0, 1); 2], wide(f64::NAN, true)),
            [1, 1]
        );
        // Boxes are 0.25 wide, so centres 5.2 apart leave a gap of 4.95, and 5.3 one of 5.05.
        assert_eq!(
            counts(
                vec![drop(0.0, 64.0, 1), drop(5.2, 64.0, 1)],
                wide(5.0, false)
            ),
            [0, 2]
        );
        assert_eq!(
            counts(
                vec![drop(0.0, 64.0, 1), drop(5.3, 64.0, 1)],
                wide(5.0, false)
            ),
            [1, 1]
        );
        assert_eq!(
            counts(
                vec![drop(0.0, 64.0, 1), drop(5.2, 64.0, 1)],
                Settings::VANILLA
            ),
            [1, 1]
        );
    }

    #[test]
    fn check_y_adds_the_distance_above_and_below() {
        let stacked = || vec![drop(0.0, 64.0, 1), drop(0.0, 67.0, 1)];
        assert_eq!(counts(stacked(), wide(5.0, false)), [1, 1]);
        assert_eq!(counts(stacked(), wide(5.0, true)), [0, 2]);
        assert_eq!(
            counts(
                vec![drop(0.0, 64.0, 1), drop(0.0, 59.0, 1)],
                wide(5.0, true)
            ),
            [0, 2]
        );
        assert_eq!(
            counts(
                vec![drop(0.0, 64.0, 1), drop(0.0, 70.0, 1)],
                wide(5.0, true)
            ),
            [1, 1]
        );
    }

    #[test]
    fn the_smaller_stack_joins_the_larger_and_only_when_both_fit() {
        assert_eq!(
            counts(
                vec![drop(0.0, 64.0, 9), drop(1.0, 64.0, 5)],
                wide(5.0, false)
            ),
            [14, 0]
        );
        assert_eq!(
            counts(
                vec![drop(0.0, 64.0, 5), drop(1.0, 64.0, 9)],
                wide(5.0, false)
            ),
            [0, 14]
        );
        assert_eq!(
            counts(
                vec![drop(0.0, 64.0, 40), drop(1.0, 64.0, 30)],
                wide(5.0, false)
            ),
            [40, 30]
        );
    }

    #[test]
    fn a_pile_collapses_and_no_item_is_lost() {
        let pile: Vec<_> = (0..500)
            .map(|i| drop(f64::from(i % 20), 64.0, 1 + i as u32 % 7))
            .collect();
        let before: u32 = pile.iter().map(|drop| drop.count).sum();
        let after = counts(pile, wide(25.0, false));
        assert_eq!(after.iter().sum::<u32>(), before);
        assert!(after.iter().all(|&count| count <= 64));
        assert!(after.iter().filter(|&&count| count > 0).count() < 50);
    }

    #[test]
    fn the_merged_stack_keeps_the_longer_delay_and_the_younger_age() {
        let mut drops = vec![drop(0.0, 64.0, 1), drop(1.0, 64.0, 5)];
        (drops[0].age, drops[0].pickup_delay) = (20, 30);
        let stacks = one_kind(&drops);
        pass(&mut drops, wide(5.0, false), &stacks);
        // The delay counts down once more when the second item has its turn.
        assert_eq!(
            (drops[1].count, drops[1].age, drops[1].pickup_delay),
            (6, 20, 29)
        );
    }

    #[test]
    fn an_item_on_its_last_tick_is_saved_by_a_younger_one() {
        let mut drops = vec![drop(0.0, 64.0, 5), drop(1.0, 64.0, 1)];
        (drops[0].age, drops[0].ticked, drops[1].ticked) = (LIFETIME - 1, false, false);
        let stacks = one_kind(&drops);
        merge(&mut drops, &[0], wide(2.0, true), Cause::Tick, &stacks);
        assert_eq!((drops[0].count, drops[0].age), (6, 100));
    }

    #[test]
    fn full_expired_endless_and_unpickable_items_stay_apart() {
        let changes: [fn(&mut Drop); 5] = [
            |drop| drop.count = 64,
            |drop| drop.age = LIFETIME + 1,
            |drop| drop.age = ENDLESS,
            |drop| drop.pickup_delay = NO_PICKUP[0],
            |drop| drop.pickup_delay = NO_PICKUP[1],
        ];
        for change in changes {
            for which in 0..2 {
                let mut drops = vec![drop(0.0, 64.0, 1), drop(1.0, 64.0, 1)];
                change(&mut drops[which]);
                let before: Vec<_> = drops.iter().map(|drop| drop.count).collect();
                assert_eq!(counts(drops, wide(5.0, true)), before);
            }
        }
    }

    #[test]
    fn a_teleported_item_merges_even_when_endless() {
        let changes: [fn(&mut Drop); 2] = [
            |drop| drop.age = ENDLESS,
            |drop| drop.pickup_delay = NO_PICKUP[0],
        ];
        for change in changes {
            let mut drops = vec![drop(0.0, 64.0, 1), drop(1.0, 64.0, 5), drop(-1.0, 64.0, 9)];
            for drop in &mut drops {
                drop.ticked = false;
            }
            change(&mut drops[0]);
            let arrived = drops[0];
            let stacks = one_kind(&drops);
            merge(&mut drops, &[0], wide(2.0, true), Cause::Tick, &stacks);
            assert_eq!(drops[0], arrived);
            merge(&mut drops, &[0], wide(2.0, true), Cause::Teleport, &stacks);
            assert_eq!((drops[0].count, drops[1].count), (0, 6));
            assert!(drops[1].age == arrived.age.min(100));
            assert!(drops[1].pickup_delay == arrived.pickup_delay);
        }
    }

    #[test]
    fn different_items_and_different_components_stay_apart() {
        let two = || vec![drop(0.0, 64.0, 1), drop(1.0, 64.0, 1)];
        let mut stacks = one_kind(&two());
        stacks.equal = false;
        let mut drops = two();
        pass(&mut drops, wide(5.0, false), &stacks);
        assert_eq!(drops, two());
        (stacks.equal, stacks.kinds[1]) = (true, 1);
        pass(&mut drops, wide(5.0, false), &stacks);
        assert_eq!(drops, two());
    }

    #[test]
    fn a_waiting_item_does_not_search_but_can_be_found() {
        let mut drops = vec![drop(0.0, 64.0, 1), drop(1.0, 64.0, 1)];
        let stacks = one_kind(&drops);
        merge(&mut drops, &[], wide(5.0, false), Cause::Tick, &stacks);
        assert_eq!((drops[0].count, drops[1].count), (1, 1));
        merge(&mut drops, &[1], wide(5.0, false), Cause::Tick, &stacks);
        assert_eq!((drops[0].count, drops[1].count), (2, 0));
    }

    #[test]
    fn neighbours_are_tried_in_the_levels_order() {
        let mut drops = vec![drop(0.0, 64.0, 1), drop(1.0, 64.0, 5), drop(-1.0, 64.0, 5)];
        let mut stacks = one_kind(&drops);
        stacks.reversed = true;
        merge(&mut drops, &[0], wide(2.0, false), Cause::Tick, &stacks);
        let counts: Vec<_> = drops.iter().map(|drop| drop.count).collect();
        assert_eq!(counts, [0, 5, 6]);
    }

    #[test]
    fn a_later_item_is_found_where_it_was_before_its_turn() {
        // The second item ends the tick in reach, but was out of reach at the first one's turn.
        let mut drops = vec![drop(0.0, 64.0, 1), drop(5.2, 64.0, 1)];
        drops[1].moved[0] = -0.2;
        let stacks = one_kind(&drops);
        merge(&mut drops, &[0], wide(5.0, false), Cause::Tick, &stacks);
        assert_eq!(drops[0].count, 1);
        drops[1].moved[0] = 0.2;
        merge(&mut drops, &[0], wide(5.0, false), Cause::Tick, &stacks);
        assert_eq!(drops[0].count, 0);
    }

    #[test]
    fn stacks_over_64_give_the_excess_back() {
        let mut drops = vec![drop(0.0, 64.0, 70), drop(1.0, 64.0, 5)];
        let mut stacks = one_kind(&drops);
        stacks.limit = 99;
        merge(&mut drops, &[0], wide(2.0, true), Cause::Tick, &stacks);
        assert_eq!((drops[0].count, drops[1].count), (64, 11));
    }

    /// Filing the items by column finds what looking at all of them finds.
    #[test]
    fn many_items_merge_as_few_do() {
        let mut seed = 1u32;
        let mut random = move |below: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % below
        };
        let places = [wide(0.5, false), wide(2.0, true), wide(30.0, true)];
        let kinds = [(64, false), (64, true), (99, true)];
        for (settings, (limit, reversed)) in places
            .into_iter()
            .flat_map(|place| kinds.map(|kind| (place, kind)))
        {
            let mut drops: Vec<_> = (0..700)
                .map(|_| {
                    let mut drop = drop(0.0, 60.0 + f64::from(random(8)), 1 + random(limit));
                    for (axis, at) in [(0, random(6000)), (2, random(6000))] {
                        let at = f64::from(at) / 100.0 - 30.0;
                        (drop.min[axis], drop.max[axis]) = (at - 0.125, at + 0.125);
                        drop.moved[axis] = f64::from(random(100)) / 100.0 - 0.5;
                    }
                    drop
                })
                .collect();
            let mut one_by_one = drops.clone();
            let mut stacks = one_kind(&drops);
            stacks.kinds = (0..700).map(|i| i % 3).collect();
            (stacks.limit, stacks.reversed) = (limit, reversed);
            pass(&mut drops, settings, &stacks);
            // One search over 700 items is below the limit for filing them.
            for i in 0..700 {
                merge(&mut one_by_one, &[i], settings, Cause::Tick, &stacks);
            }
            assert_eq!(drops, one_by_one);
            assert!(drops.iter().any(|drop| drop.count == 0));
        }
    }

    #[test]
    fn resting_items_search_every_40_ticks_and_moving_ones_every_2() {
        let (here, next) = ([0.5, 64.0, 0.5], [1.5, 64.0, 0.5]);
        let due = |from, to| (0..=80).filter(|&t| searches(t, from, to)).count();
        assert_eq!(due(here, here), 2);
        assert_eq!(due(here, next), 40);
        assert!(!searches(0, here, next));
    }
}
