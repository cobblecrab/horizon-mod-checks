//! The original's rules as Java runs them, one item after the other, against [`super::merge`] on
//! random levels. Written from `ItemEntity` (Minecraft 26.1.2) and the original's mixin.
use super::*;

/// The generator behind `java.util.Random`-like draws; the numbers only have to repeat.
struct Random(u64);

impl Random {
    fn unit(&mut self) -> f64 {
        self.0 = (self.0.wrapping_mul(6364136223846793005)).wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }
    fn below(&mut self, n: u32) -> u32 {
        (self.unit() * f64::from(n)) as u32
    }
    fn chance(&mut self, one_in: u32) -> bool {
        self.below(one_in) == 0
    }
}

#[derive(Clone, Debug)]
struct Item {
    at: [f64; 3],
    speed: [f64; 3],
    count: u32,
    age: i32,
    delay: i64,
    gone: bool,
    /// Whether this tick is one on which it searches.
    due: bool,
    /// Where it comes among the items of its section: the later it entered, the later.
    entered: u32,
}

const ENDLESS_DELAY: i64 = i16::MAX as i64;
/// Smaller than the game's 16, so that many items cross into another section.
const SECTION: f64 = 4.0;

fn section(at: [f64; 3]) -> [i32; 3] {
    [0, 2, 1].map(|axis| (at[axis] / SECTION).floor() as i32)
}

struct Level {
    items: Vec<Item>,
    settings: Settings,
    kinds: Vec<u32>,
    limits: Vec<u32>,
    /// What the next item to enter a section gets.
    next: u32,
    /// In the port: each item's section before the tick, and its `entered`.
    before: Vec<([i32; 3], u32)>,
}

impl Stacks for Level {
    type Order = ([i32; 3], u32);
    fn limit(&self, i: usize) -> u32 {
        self.limits[i]
    }
    fn alike(&self, i: usize, j: usize) -> bool {
        self.kinds[i] == self.kinds[j]
    }
    fn same(&self, _: usize, _: usize) -> bool {
        true
    }
    fn order(&self, i: usize, waiting: bool) -> Self::Order {
        let item = &self.items[i];
        if waiting {
            self.before[i]
        } else {
            (section(item.at), item.entered)
        }
    }
}

impl Level {
    fn random(random: &mut Random) -> Self {
        let most = if random.chance(50) { 120 } else { 12 };
        let n = 2 + random.below(most);
        let side = 3.0 + random.unit() * 12.0;
        let over_64 = random.chance(4);
        let mut level = Self {
            items: vec![],
            settings: Settings {
                radius: [0.5, 1.3, 2.0, 5.0][random.below(4) as usize],
                check_y: random.chance(2),
            },
            kinds: vec![],
            limits: vec![],
            next: n,
            before: vec![],
        };
        let mut entered: Vec<u32> = (0..n).collect();
        for i in 0..n {
            let j = random.below(n);
            entered.swap(i as usize, j as usize);
            let kind = random.below(2);
            let limit = if over_64 { 99 } else { [64, 16][kind as usize] };
            level.kinds.push(kind);
            level.limits.push(limit);
            let moves = random.chance(2);
            level.items.push(Item {
                at: [0, 1, 2].map(|_| random.unit() * side),
                speed: [0, 1, 2].map(|_| {
                    if moves {
                        random.unit() * 1.4 - 0.7
                    } else {
                        0.0
                    }
                }),
                count: 1 + random.below(limit),
                age: if random.chance(20) {
                    ENDLESS
                } else {
                    random.below(5990) as i32
                },
                delay: match random.below(6) {
                    0 => ENDLESS_DELAY,
                    1 => 1 + i64::from(random.below(40)),
                    2 => 1,
                    _ => 0,
                },
                gone: false,
                due: random.chance(2),
                entered: 0,
            });
        }
        for (item, entered) in level.items.iter_mut().zip(entered) {
            item.entered = entered;
        }
        level
    }

    /// `isMergable`.
    fn mergable(&self, i: usize) -> bool {
        let item = &self.items[i];
        !item.gone
            && item.delay != ENDLESS_DELAY
            && item.age != ENDLESS
            && item.age < LIFETIME
            && item.count < self.limits[i]
    }

    /// The original's `mergeWithNeighbours`.
    fn merge_with_neighbours(&mut self, me: usize) {
        let up = if self.settings.check_y {
            self.settings.radius
        } else {
            0.0
        };
        let reach = [self.settings.radius, up, self.settings.radius];
        let bounds = |at: [f64; 3]| {
            (
                [at[0] - 0.125, at[1], at[2] - 0.125],
                [at[0] + 0.125, at[1] + 0.25, at[2] + 0.125],
            )
        };
        let (min, max) = bounds(self.items[me].at);
        let mut found: Vec<usize> = (0..self.items.len())
            .filter(|&other| {
                let (low, high) = bounds(self.items[other].at);
                other != me
                    && self.mergable(other)
                    && (0..3).all(|a| low[a] < max[a] + reach[a] && high[a] > min[a] - reach[a])
            })
            .collect();
        found.sort_by_key(|&other| (section(self.items[other].at), self.items[other].entered));
        for other in found {
            // `tryToMerge` and `areMergable`.
            let (mine, theirs) = (self.items[me].count, self.items[other].count);
            if self.kinds[me] == self.kinds[other] && mine + theirs <= self.limits[other] {
                if theirs < mine {
                    self.join(me, other);
                } else {
                    self.join(other, me);
                }
            }
            if self.items[me].gone {
                break;
            }
        }
    }

    /// `merge(to, from)`.
    fn join(&mut self, to: usize, from: usize) {
        let room = i64::from(self.limits[to].min(64)) - i64::from(self.items[to].count);
        let moved = room.min(i64::from(self.items[from].count));
        let from_item = self.items[from].clone();
        let to_item = &mut self.items[to];
        to_item.count = (i64::from(to_item.count) + moved) as u32;
        to_item.delay = to_item.delay.max(from_item.delay);
        to_item.age = to_item.age.min(from_item.age);
        self.items[from].count = (i64::from(from_item.count) - moved) as u32;
        self.items[from].gone = self.items[from].count == 0;
    }

    /// Each item's `tick`, in turn.
    fn tick(&mut self) {
        for i in 0..self.items.len() {
            if self.items[i].gone {
                continue;
            }
            self.items[i].move_and_wait(&mut self.next);
            if self.items[i].due && self.mergable(i) {
                self.merge_with_neighbours(i);
            }
            self.items[i].grow_old();
        }
    }

    /// The same tick as the port does it: the last tick's search, the game's own tick, then the
    /// others' searches.
    fn tick_as_ported(&mut self) {
        let searching = self.which(|item| item.due && !item.gone);
        self.search(&searching, Cause::LastTick, |_| (false, false));
        let before = self.items.clone();
        self.before = (before.iter())
            .map(|item| (section(item.at), item.entered))
            .collect();
        for item in self.items.iter_mut().filter(|item| !item.gone) {
            item.move_and_wait(&mut self.next);
            item.grow_old();
        }
        let searching = self.which(|item| item.due && !item.gone);
        self.search(&searching, Cause::Tick, |i| (true, before[i].delay == 1));
    }

    fn which(&self, pick: impl Fn(&Item) -> bool) -> Vec<usize> {
        (0..self.items.len())
            .filter(|&i| pick(&self.items[i]))
            .collect()
    }

    fn search(&mut self, due: &[usize], cause: Cause, turn: impl Fn(usize) -> (bool, bool)) {
        let mut drops: Vec<Drop> = (self.items.iter().enumerate())
            .map(|(i, item)| Drop {
                min: [item.at[0] - 0.125, item.at[1], item.at[2] - 0.125],
                max: [item.at[0] + 0.125, item.at[1] + 0.25, item.at[2] + 0.125],
                moved: item.speed,
                count: if item.gone { 0 } else { item.count },
                age: item.age,
                pickup_delay: item.delay,
                ticked: turn(i).0,
                just_ready: turn(i).1,
            })
            .collect();
        merge(&mut drops, due, self.settings, cause, self);
        for (item, drop) in self.items.iter_mut().zip(drops) {
            if !item.gone {
                (item.count, item.age, item.delay) = (drop.count, drop.age, drop.pickup_delay);
                item.gone = drop.count == 0;
            }
        }
    }

    /// Count, age and pickup delay of what is left.
    fn state(&self) -> Vec<Option<(u32, i32, i64)>> {
        (self.items.iter())
            .map(|item| (!item.gone).then_some((item.count, item.age, item.delay)))
            .collect()
    }

    fn total(&self) -> u32 {
        (self.items.iter().filter(|item| !item.gone))
            .map(|item| item.count)
            .sum()
    }
}

impl Item {
    fn move_and_wait(&mut self, next: &mut u32) {
        if self.delay > 0 && self.delay != ENDLESS_DELAY {
            self.delay -= 1;
        }
        let from = section(self.at);
        self.at = std::array::from_fn(|axis| self.at[axis] + self.speed[axis]);
        if section(self.at) != from {
            self.entered = *next;
            *next += 1;
        }
    }

    fn grow_old(&mut self) {
        if !self.gone && self.age != ENDLESS {
            self.age += 1;
            self.gone = self.age >= LIFETIME;
        }
    }
}

fn copy(level: &Level) -> Level {
    Level {
        items: level.items.clone(),
        settings: level.settings,
        kinds: level.kinds.clone(),
        limits: level.limits.clone(),
        next: level.next,
        before: level.before.clone(),
    }
}

#[test]
fn random_ticks_match_java() {
    let mut random = Random(99);
    let mut merged = 0;
    for case in 0..20_000 {
        let mut java = Level::random(&mut random);
        let mut port = copy(&java);
        java.tick();
        port.tick_as_ported();
        assert_eq!(port.state(), java.state(), "tick {case}");
        merged += java.items.iter().filter(|item| item.gone).count();
    }
    assert!(merged > 5_000, "only {merged} merges: nothing was tested");
}

/// An item that arrives in a level or is teleported searches at once, whatever its own state.
#[test]
fn random_teleports_match_java() {
    let mut random = Random(7);
    let mut merged = 0;
    for case in 0..20_000 {
        let mut java = Level::random(&mut random);
        let mut port = copy(&java);
        java.merge_with_neighbours(0);
        port.search(&[0], Cause::Teleport, |_| (false, false));
        assert_eq!(port.state(), java.state(), "teleport {case}");
        merged += java.items.iter().filter(|item| item.gone).count();
    }
    assert!(merged > 1_000, "only {merged} merges: nothing was tested");
}

/// Items on their very last tick among others. The port searches for them before the tick, since
/// the game's tick removes them, so in crowds a few cases differ. The bounds are what was measured.
#[test]
fn random_last_ticks_lose_next_to_nothing_more_than_java() {
    for (one_in, least_same, most_lost) in [(None, 96, 10), (Some(3), 94, 60)] {
        let mut random = Random(21);
        let (mut same, mut kept_more, mut kept_less) = (0, 0, 0);
        for _ in 0..20_000 {
            let mut java = Level::random(&mut random);
            for i in 0..java.items.len() {
                let expires = match one_in {
                    None => i == java.items.len() - 1,
                    Some(n) => random.chance(n),
                };
                java.items[i].speed = [0.0; 3];
                if expires {
                    java.items[i].age = LIFETIME - 1;
                }
            }
            let mut port = copy(&java);
            java.tick();
            port.tick_as_ported();
            same += u32::from(port.state() == java.state());
            kept_more += u32::from(port.total() > java.total());
            kept_less += u32::from(port.total() < java.total());
        }
        println!("of 20000: {same} the same, {kept_more} keep more, {kept_less} keep less");
        assert!(same >= least_same * 200, "only {same} match");
        assert!(kept_less <= most_lost, "{kept_less} lose more than Java");
    }
}
