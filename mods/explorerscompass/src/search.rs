//! The search itself, step by step as the original takes them (`worker` in the original).
//!
//! It knows nothing of the game: the ground is a [`Ground`] and the compasses are a [`Compasses`]. What the original does by
//! accident is kept, such as that everybody shares one [`Search::manager`].
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::java::Random;
use crate::settings::Common;
use crate::structures::{Set, Spread};

pub type Pos = [i32; 3];
pub type Chunk = [i32; 2];
/// Which search a compass was used for.
pub type Id = u64;

/// Where in a dimension the structures start.
pub trait Ground: Send + Sync {
    /// The seed the structures are placed with.
    fn seed(&self) -> i64;
    /// The chunks of a set that lies in rings.
    fn rings(&self, set: &str) -> Vec<Chunk>;
    /// The first of `structures` that starts in `chunk`.
    fn start(&self, structures: &[String], chunk: Chunk) -> Option<String>;
    /// The same for the one chunk that a set of [`Spread::Random`] picked, which can be answered faster.
    fn spread_start(&self, structures: &[String], chunk: Chunk) -> Option<String> {
        self.start(structures, chunk)
    }
}

/// What a search writes to its compass.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Radius(i32),
    Found { structure: String, is_group: bool, x: i32, z: i32, before: Vec<Pos>, samples: i32, display: bool, durability: i32 },
    NotFound { structure: String, radius: i32, samples: i32 },
}

/// The compasses in the game, by the search each was used for.
pub trait Compasses {
    /// Whether the compass is still the item the search began with.
    fn holds(&mut self, id: Id) -> bool;
    fn change(&mut self, id: Id, change: Change);
}

/// What to search, from where.
pub struct Plan {
    pub id: Id,
    pub start: Pos,
    /// The structure, or the group when a new search was for one. It is told when nothing was found.
    pub asked: String,
    pub is_group: bool,
    pub placements: Vec<(Set, Vec<String>)>,
    pub ground: Arc<dyn Ground>,
    pub found_before: Vec<Pos>,
}

enum Step {
    Random { spacing: i32, separation: i32, triangular: bool, salt: i32, x: i32, z: i32, length: i32 },
    Rings { chunks: Option<Vec<Chunk>>, next: usize, nearest: f64, closest: Option<(Pos, String)> },
    Other { chunk: Chunk, length: i32, next_length: f64, direction: Direction },
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    /// Before the first step.
    Up,
    North,
    East,
    South,
    West,
}

struct Worker {
    id: Id,
    ground: Arc<dyn Ground>,
    start: Pos,
    current: Pos,
    set: Set,
    structures: Vec<String>,
    asked: String,
    is_group: bool,
    samples: i32,
    finished: bool,
    last_threshold: i32,
    /// One list for all workers of a search.
    before: Arc<Mutex<Vec<Pos>>>,
    step: Step,
}

/// `Mth.sqrt((float) distSqr)`, without the part behind the point.
fn distance(from: Pos, to: Pos) -> i32 {
    let [x, z] = [0, 2].map(|i| f64::from(to[i]) - f64::from(from[i]));
    f64::from((x * x + z * z) as f32).sqrt() as f32 as i32
}

fn rounded(radius: i32) -> i32 {
    radius / 250 * 250
}

/// The block in the middle of a chunk, at height 0.
fn middle(chunk: Chunk) -> Pos {
    [chunk[0].wrapping_mul(16).wrapping_add(8), 0, chunk[1].wrapping_mul(16).wrapping_add(8)]
}

/// `RandomSpreadStructurePlacement.getPotentialStructureChunk`.
fn picked(seed: i64, [spacing, separation, salt]: [i32; 3], triangular: bool, near: Chunk) -> Chunk {
    let cell = near.map(|at| at.div_euclid(spacing));
    let seed = i64::from(cell[0])
        .wrapping_mul(341_873_128_712)
        .wrapping_add(i64::from(cell[1]).wrapping_mul(132_897_987_541))
        .wrapping_add(seed)
        .wrapping_add(i64::from(salt));
    let mut random = Random::new(seed);
    let limit = spacing - separation;
    cell.map(|at| {
        let within = if triangular { (random.below(limit) + random.below(limit)) / 2 } else { random.below(limit) };
        at.wrapping_mul(spacing).wrapping_add(within)
    })
}

impl Worker {
    fn new(plan: &Plan, set: Set, structures: Vec<String>, before: Arc<Mutex<Vec<Pos>>>) -> Self {
        let step = match set.spread {
            Spread::Random { spacing, separation, triangular, salt } => {
                Step::Random { spacing, separation, triangular, salt, x: 0, z: 0, length: 0 }
            }
            Spread::Rings => Step::Rings { chunks: None, next: 0, nearest: f64::MAX, closest: None },
            Spread::Other => Step::Other {
                chunk: [plan.start[0] >> 4, plan.start[2] >> 4],
                length: 0,
                next_length: 1.0,
                direction: Direction::Up,
            },
        };
        Self {
            id: plan.id,
            ground: plan.ground.clone(),
            start: plan.start,
            current: plan.start,
            set,
            structures,
            asked: plan.asked.clone(),
            is_group: plan.is_group,
            samples: 0,
            finished: false,
            last_threshold: 0,
            before,
            step,
        }
    }

    fn name(&self) -> &'static str {
        match self.step {
            Step::Random { .. } => "RandomSpreadSearchWorker",
            Step::Rings { .. } => "ConcentricRingsSearchWorker",
            Step::Other { .. } => "GenericSearchWorker",
        }
    }
    fn radius(&self) -> i32 {
        distance(self.start, self.current)
    }
    /// The radius as the log says it. Rings have none.
    fn told_radius(&self) -> String {
        match self.step {
            Step::Rings { .. } => String::new(),
            _ => format!("{} radius, ", self.radius()),
        }
    }
    fn before(&self) -> std::sync::MutexGuard<'_, Vec<Pos>> {
        self.before.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn has_work(&self, settings: &Common) -> bool {
        let goes_on = !self.finished
            && i32::try_from(self.before().len()).is_ok_and(|found| found <= settings.max_next_searches)
            && self.samples < settings.max_samples;
        goes_on
            && match &self.step {
                Step::Rings { chunks, next, .. } => chunks.as_ref().is_none_or(|chunks| *next < chunks.len()),
                _ => self.radius() < settings.max_radius,
            }
    }

    /// Shows the radius on the compass, in steps of 250 blocks.
    fn show_radius(&mut self, compasses: &mut dyn Compasses) {
        let radius = self.radius();
        if radius > 250 && radius / 250 > self.last_threshold {
            if compasses.holds(self.id) {
                compasses.change(self.id, Change::Radius(rounded(radius)));
            }
            self.last_threshold = radius / 250;
        }
    }

    /// The place of a structure in `chunk`, if it wasn't found before.
    fn look(&self, chunk: Chunk) -> Option<(Pos, String)> {
        let found = match self.step {
            Step::Random { .. } => self.ground.spread_start(&self.structures, chunk),
            _ => self.ground.start(&self.structures, chunk),
        };
        let place = self.set.place(chunk);
        found.filter(|_| !self.before().contains(&place)).map(|structure| (place, structure))
    }
}

/// Everything that searches.
pub struct Search {
    /// What the log calls it, eight letters and digits.
    name: String,
    log: fn(&str),
    workers: HashMap<u32, Worker>,
    last: u32,
    /// The search of the moment, for the whole server: the worker that runs, and those that come after it.
    manager: VecDeque<u32>,
    /// Those that get time in every tick (`WorldWorkerManager.workers`).
    running: Vec<u32>,
    /// The place in `running` of the one whose turn is next.
    index: usize,
}

impl Search {
    pub fn new(name: String, log: fn(&str)) -> Self {
        Self { name, log, workers: HashMap::new(), last: 0, manager: VecDeque::new(), running: Vec::new(), index: 0 }
    }

    fn say(&self, worker: &Worker, what: &str) {
        (self.log)(&format!("SearchWorkerManager {}: {} {what}", self.name, worker.name()));
    }

    /// Whether there is nothing to do.
    pub fn is_idle(&self) -> bool {
        self.running.is_empty()
    }

    /// The searches that can still write to their compass.
    pub fn ids(&self) -> HashSet<Id> {
        self.workers.values().map(|worker| worker.id).collect()
    }

    /// Stops every search there is, whoever began it.
    pub fn stop(&mut self) {
        for worker in &self.manager {
            if let Some(worker) = self.workers.get(worker) {
                self.say(worker, &format!("stopped with {}{} samples", worker.told_radius(), worker.samples));
            }
            if let Some(worker) = self.workers.get_mut(worker) {
                worker.finished = true;
            }
        }
    }

    /// Stops every search, and forgets those that wait. What a crouching player does.
    pub fn stop_and_clear(&mut self) {
        self.stop();
        self.manager.clear();
        self.tidy();
    }

    /// The server stops.
    pub fn forget(&mut self) {
        self.running.clear();
        self.tidy();
    }

    /// Starts a search in place of every other one.
    pub fn begin(&mut self, plan: Plan, settings: &Common, compasses: &mut dyn Compasses) {
        self.stop();
        self.manager.clear();
        let before = Arc::new(Mutex::new(plan.found_before.clone()));
        for (set, structures) in plan.placements.clone() {
            self.last = self.last.wrapping_add(1);
            self.workers.insert(self.last, Worker::new(&plan, set, structures, before.clone()));
            self.manager.push_back(self.last);
        }
        if !self.start_first(settings, compasses) {
            self.failed(plan.id, &plan.asked, 0, 0, settings, compasses);
        }
        self.tidy();
    }

    /// `SearchWorkerManager.start`.
    fn start_first(&mut self, settings: &Common, compasses: &mut dyn Compasses) -> bool {
        let Some(&first) = self.manager.front() else {
            return false;
        };
        let Some(worker) = self.workers.get(&first) else {
            return true;
        };
        if compasses.holds(worker.id) {
            if settings.max_radius > 0 {
                let radius = match worker.step {
                    Step::Rings { .. } => String::new(),
                    _ => format!("{} max radius, ", settings.max_radius),
                };
                let (samples, before) = (settings.max_samples, worker.before().len());
                self.say(worker, &format!("starting with {radius}{samples} max samples, {before} previous locations"));
                self.running.push(first);
            } else if let Some(mut worker) = self.workers.remove(&first) {
                self.fail(&mut worker, settings, compasses);
                self.workers.insert(first, worker);
            }
        }
        true
    }

    /// `ExplorersCompassItem.fail`: the next worker's turn, or nothing was found.
    fn failed(&mut self, id: Id, asked: &str, radius: i32, samples: i32, settings: &Common, compasses: &mut dyn Compasses) {
        self.manager.pop_front();
        if !self.start_first(settings, compasses) {
            compasses.change(id, Change::NotFound { structure: asked.to_owned(), radius, samples });
        }
    }

    fn fail(&mut self, worker: &mut Worker, settings: &Common, compasses: &mut dyn Compasses) {
        self.say(worker, &format!("failed with {}{} samples", worker.told_radius(), worker.samples));
        if compasses.holds(worker.id) {
            self.failed(worker.id, &worker.asked, rounded(worker.radius()), worker.samples, settings, compasses);
        } else {
            self.say(worker, "found invalid compass after failed search");
        }
        worker.finished = true;
    }

    fn succeed(&mut self, worker: &mut Worker, (place, structure): (Pos, String), settings: &Common, compasses: &mut dyn Compasses) {
        worker.before().push(place);
        self.say(worker, &format!("succeeded with {}{} samples", worker.told_radius(), worker.samples));
        if compasses.holds(worker.id) {
            let display = settings.display_coordinates;
            let change = Change::Found {
                structure,
                is_group: worker.is_group,
                x: place[0],
                z: place[2],
                before: worker.before().clone(),
                samples: worker.samples,
                display,
                durability: settings.compass_durability,
            };
            compasses.change(worker.id, change);
            self.manager.clear();
        } else {
            self.say(worker, "found invalid compass after successful search");
        }
        worker.finished = true;
    }

    /// Works until `end` (`WorldWorkerManager.tick`).
    pub fn work(&mut self, end: Instant, settings: &Common, compasses: &mut dyn Compasses) {
        self.index = 0;
        let mut task = self.next();
        while let Some(now) = task {
            if Instant::now() >= end {
                break;
            }
            let Some(mut worker) = self.workers.remove(&now) else {
                task = self.next();
                continue;
            };
            let again = self.step(&mut worker, settings, compasses);
            let has_work = worker.has_work(settings);
            self.workers.insert(now, worker);
            if !has_work {
                if let Some(at) = self.running.iter().position(|other| *other == now) {
                    self.running.remove(at);
                }
                self.index -= 1;
                task = self.next();
            } else if !again {
                task = self.next();
            }
        }
        self.tidy();
    }

    fn next(&mut self) -> Option<u32> {
        let next = self.running.get(self.index).copied();
        self.index += usize::from(next.is_some());
        next
    }

    /// Drops the workers nobody can reach any more.
    fn tidy(&mut self) {
        let (manager, running) = (&self.manager, &self.running);
        self.workers.retain(|worker, _| manager.contains(worker) || running.contains(worker));
    }

    /// One step of a worker (`doWork`). Says whether it goes on in this tick.
    fn step(&mut self, worker: &mut Worker, settings: &Common, compasses: &mut dyn Compasses) -> bool {
        match worker.step {
            Step::Random { .. } => self.step_random(worker, settings, compasses),
            Step::Rings { .. } => return self.step_rings(worker, settings, compasses),
            Step::Other { .. } => self.step_other(worker, settings, compasses),
        }
        if worker.has_work(settings) {
            return true;
        }
        if !worker.finished {
            self.fail(worker, settings, compasses);
        }
        false
    }

    /// In squares around the player, one place each time.
    fn step_random(&mut self, worker: &mut Worker, settings: &Common, compasses: &mut dyn Compasses) {
        worker.show_radius(compasses);
        if !worker.has_work(settings) {
            return;
        }
        let Step::Random { spacing, separation, triangular, salt, x, z, length } = worker.step else {
            return;
        };
        if x.abs() == length || z.abs() == length {
            let near = [
                (worker.start[0] >> 4).wrapping_add(spacing.wrapping_mul(x)),
                (worker.start[2] >> 4).wrapping_add(spacing.wrapping_mul(z)),
            ];
            let chunk = picked(worker.ground.seed(), [spacing, separation, salt], triangular, near);
            worker.current = middle(chunk);
            let found = worker.look(chunk);
            worker.samples += 1;
            if let Some(found) = found {
                self.succeed(worker, found, settings, compasses);
            }
        }
        if let Step::Random { x, z, length, .. } = &mut worker.step {
            *z += 1;
            if *z > *length {
                *x += 1;
                if *x > *length {
                    *length += 1;
                    *x = -*length;
                }
                *z = -*length;
            }
        }
    }

    /// Every place in the rings, for the nearest.
    fn step_rings(&mut self, worker: &mut Worker, settings: &Common, compasses: &mut dyn Compasses) -> bool {
        if let Step::Rings { chunks: chunks @ None, .. } = &mut worker.step {
            let rings = worker.ground.rings(&worker.set.id);
            worker.finished |= rings.is_empty();
            *chunks = Some(rings);
        }
        worker.show_radius(compasses);
        let Step::Rings { chunks: Some(chunks), next, nearest, closest } = &worker.step else {
            return false;
        };
        if worker.has_work(settings) {
            let chunk = chunks[*next];
            worker.current = middle(chunk);
            let away = [0, 1, 2].map(|i| f64::from(worker.start[i]) - f64::from(worker.current[i]));
            let away = away.iter().map(|side| side * side).sum::<f64>();
            let found = (closest.is_none() || away < *nearest).then(|| worker.look(chunk)).flatten();
            worker.samples += 1;
            if let Step::Rings { next, nearest, closest, .. } = &mut worker.step {
                *next += 1;
                if found.is_some() {
                    (*nearest, *closest) = (away, found);
                }
            }
        }
        if worker.has_work(settings) {
            return true;
        }
        // Also when somebody stopped it: with a place found by then, it succeeds all the same.
        let closest = match &worker.step {
            Step::Rings { closest, .. } => closest.clone(),
            _ => None,
        };
        if let Some(closest) = closest {
            self.succeed(worker, closest, settings, compasses);
        } else if !worker.finished {
            self.fail(worker, settings, compasses);
        }
        false
    }

    /// Chunk by chunk, in a spiral from where the player is.
    fn step_other(&mut self, worker: &mut Worker, settings: &Common, compasses: &mut dyn Compasses) {
        use Direction::{East, North, South, Up, West};
        if !worker.has_work(settings) {
            return;
        }
        let Step::Other { chunk, direction, .. } = &mut worker.step else {
            return;
        };
        match direction {
            Up => {}
            North => chunk[1] -= 1,
            East => chunk[0] += 1,
            South => chunk[1] += 1,
            West => chunk[0] -= 1,
        }
        let chunk = *chunk;
        worker.current = middle(chunk);
        if let Some(found) = worker.look(chunk) {
            self.succeed(worker, found, settings, compasses);
        }
        worker.samples += 1;
        if let Step::Other { length, next_length, direction, .. } = &mut worker.step {
            *length += 1;
            if *length >= *next_length as i32 {
                *length = 0;
                if *direction != Up {
                    *next_length += 0.5;
                }
                *direction = match *direction {
                    Up | West => North,
                    North => East,
                    East => South,
                    South => West,
                };
            }
        }
        worker.show_radius(compasses);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet};
    use std::time::Duration;

    /// Ground on which `starts` are, that remembers where it was asked.
    #[derive(Default)]
    struct Map {
        starts: BTreeMap<Chunk, &'static str>,
        rings: Vec<Chunk>,
        asked: Mutex<Vec<Chunk>>,
    }
    impl Ground for Map {
        fn seed(&self) -> i64 {
            42
        }
        fn rings(&self, _: &str) -> Vec<Chunk> {
            self.rings.clone()
        }
        fn start(&self, structures: &[String], chunk: Chunk) -> Option<String> {
            self.asked.lock().unwrap().push(chunk);
            let start = self.starts.get(&chunk).map(|id| (*id).to_owned());
            start.filter(|id| structures.contains(id))
        }
    }

    #[derive(Default)]
    struct Hands {
        lost: HashSet<Id>,
        changes: Vec<(Id, Change)>,
    }
    impl Compasses for Hands {
        fn holds(&mut self, id: Id) -> bool {
            !self.lost.contains(&id)
        }
        fn change(&mut self, id: Id, change: Change) {
            self.changes.push((id, change));
        }
    }

    const IGLOO: &str = "minecraft:igloo";
    const SPREAD: Spread = Spread::Random { spacing: 32, separation: 8, triangular: false, salt: 14_357_618 };

    fn settings(changes: &[(&str, &str)]) -> Common {
        let mut text = crate::settings::COMMON_TEXT.to_owned();
        for (key, value) in changes {
            let lines = text.lines().map(|line| match line.trim_start().starts_with(&format!("{key} =")) {
                true => format!("\t{key} = {value}\n"),
                false => format!("{line}\n"),
            });
            text = lines.collect();
        }
        crate::settings::parse_common(&text).0
    }
    fn set(spread: Spread) -> Set {
        Set { id: "a:set".into(), structures: vec![IGLOO.into()], spread, offset: [0; 3] }
    }
    fn plan(id: Id, map: &Arc<Map>, spreads: &[Spread], before: &[Pos]) -> Plan {
        Plan {
            id,
            start: [100, 64, -100],
            asked: "a:asked".into(),
            is_group: false,
            placements: spreads.iter().map(|spread| (set(spread.clone()), vec![IGLOO.to_owned()])).collect(),
            ground: map.clone(),
            found_before: before.to_vec(),
        }
    }
    fn search() -> Search {
        Search::new("0123abcd".into(), |_| ())
    }
    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(20)
    }
    fn found(change: &Change) -> Option<(i32, i32, usize, i32)> {
        match change {
            Change::Found { x, z, before, samples, .. } => Some((*x, *z, before.len(), *samples)),
            _ => None,
        }
    }

    #[test]
    fn a_spread_structure_is_where_java_puts_it() {
        // Asked of Minecraft 26.1.2's own RandomSpreadStructurePlacement.
        for (seed, numbers, triangular, near, chunk) in JAVA_PLACES {
            assert_eq!(picked(seed, numbers, triangular, near), chunk, "{seed} {near:?}");
        }
    }
    const JAVA_PLACES: [(i64, [i32; 3], bool, Chunk, Chunk); 36] = [
        (0, [32, 8, 14357618], false, [0, 0], [14, 10]),
        (0, [32, 8, 14357618], true, [-1, 33], [-31, 39]),
        (0, [34, 8, 10387312], false, [12345, -6789], [12342, -6788]),
        (0, [34, 8, 10387312], true, [0, 0], [8, 17]),
        (0, [27, 4, 30084232], false, [-1, 33], [-20, 46]),
        (0, [27, 4, 30084232], true, [12345, -6789], [12349, -6795]),
        (0, [1, 0, 10387320], false, [0, 0], [0, 0]),
        (0, [1, 0, 10387320], true, [-1, 33], [-1, 33]),
        (0, [24, 4, 165745296], false, [12345, -6789], [12343, -6790]),
        (0, [24, 4, 165745296], true, [0, 0], [6, 11]),
        (0, [80, 20, 10387319], false, [-1, 33], [-33, 25]),
        (0, [80, 20, 10387319], true, [12345, -6789], [12347, -6770]),
        (42, [32, 8, 14357618], false, [0, 0], [1, 6]),
        (42, [32, 8, 14357618], true, [-1, 33], [-31, 48]),
        (42, [34, 8, 10387312], false, [12345, -6789], [12362, -6778]),
        (42, [34, 8, 10387312], true, [0, 0], [10, 12]),
        (42, [27, 4, 30084232], false, [-1, 33], [-21, 47]),
        (42, [27, 4, 30084232], true, [12345, -6789], [12350, -6800]),
        (42, [1, 0, 10387320], false, [0, 0], [0, 0]),
        (42, [1, 0, 10387320], true, [-1, 33], [-1, 33]),
        (42, [24, 4, 165745296], false, [12345, -6789], [12336, -6778]),
        (42, [24, 4, 165745296], true, [0, 0], [13, 13]),
        (42, [80, 20, 10387319], false, [-1, 33], [-76, 54]),
        (42, [80, 20, 10387319], true, [12345, -6789], [12350, -6769]),
        (-7234567890123456789, [32, 8, 14357618], false, [0, 0], [14, 15]),
        (-7234567890123456789, [32, 8, 14357618], true, [-1, 33], [-16, 51]),
        (-7234567890123456789, [34, 8, 10387312], false, [12345, -6789], [12352, -6790]),
        (-7234567890123456789, [34, 8, 10387312], true, [0, 0], [16, 15]),
        (-7234567890123456789, [27, 4, 30084232], false, [-1, 33], [-19, 38]),
        (-7234567890123456789, [27, 4, 30084232], true, [12345, -6789], [12354, -6792]),
        (-7234567890123456789, [1, 0, 10387320], false, [0, 0], [0, 0]),
        (-7234567890123456789, [1, 0, 10387320], true, [-1, 33], [-1, 33]),
        (-7234567890123456789, [24, 4, 165745296], false, [12345, -6789], [12352, -6791]),
        (-7234567890123456789, [24, 4, 165745296], true, [0, 0], [13, 12]),
        (-7234567890123456789, [80, 20, 10387319], false, [-1, 33], [-28, 59]),
        (-7234567890123456789, [80, 20, 10387319], true, [12345, -6789], [12349, -6772]),
    ];

    #[test]
    fn a_spread_search_goes_in_squares_and_takes_the_first() {
        let map = Arc::new(Map::default());
        let (mut search, mut hands) = (search(), Hands::default());
        let common = settings(&[("maxSamples", "25")]);
        search.begin(plan(1, &map, &[SPREAD], &[]), &common, &mut hands);
        assert!(!search.is_idle() && hands.changes.is_empty());
        search.work(soon(), &common, &mut hands);
        let asked = map.asked.lock().unwrap().clone();
        let cells: Vec<Chunk> = asked.iter().map(|chunk| chunk.map(|at| at.div_euclid(32))).collect();
        assert_eq!(cells[..5], [[0, -1], [-1, -2], [-1, -1], [-1, 0], [0, -2]]);
        assert_eq!((cells.len(), cells.iter().collect::<HashSet<_>>().len()), (25, 25));
        let last = hands.changes.last().unwrap();
        assert!(matches!(last, (1, Change::NotFound { samples: 25, structure, .. }) if structure == "a:asked"));
        assert!(search.is_idle() && search.workers.is_empty());

        // The one at the seventh place is found, and the next search goes past it.
        let map = Arc::new(Map { starts: [(asked[6], IGLOO), (asked[20], IGLOO)].into(), ..Default::default() });
        let mut hands = Hands::default();
        search.begin(plan(2, &map, &[SPREAD], &[]), &common, &mut hands);
        search.work(soon(), &common, &mut hands);
        let [x, _, z] = set(SPREAD).place(asked[6]);
        assert_eq!(hands.changes.last().and_then(|(_, change)| found(change)), Some((x, z, 1, 7)));
        search.begin(plan(3, &map, &[SPREAD], &[[x, 0, z]]), &common, &mut hands);
        search.work(soon(), &common, &mut hands);
        let [x, _, z] = set(SPREAD).place(asked[20]);
        assert_eq!(hands.changes.last().and_then(|(_, change)| found(change)), Some((x, z, 2, 21)));
    }

    #[test]
    fn a_search_ends_at_the_radius_and_shows_it_in_steps() {
        let (map, mut hands) = (Arc::new(Map::default()), Hands::default());
        let common = settings(&[("maxRadius", "3000")]);
        let mut search = search();
        search.begin(plan(1, &map, &[SPREAD], &[]), &common, &mut hands);
        search.work(soon(), &common, &mut hands);
        let mut shown = 0;
        for (_, change) in &hands.changes {
            match change {
                Change::Radius(radius) => {
                    assert!(*radius > shown && radius % 250 == 0);
                    shown = *radius;
                }
                Change::NotFound { radius, .. } => assert!(*radius >= 3000),
                Change::Found { .. } => panic!("nothing is there"),
            }
        }
        assert!(shown > 1000 && matches!(hands.changes.last(), Some((_, Change::NotFound { .. }))));
    }

    #[test]
    fn rings_give_the_nearest_and_an_empty_list_never_ends() {
        let rings = vec![[100, 0], [10, 10], [-50, 3], [9, -8]];
        let starts = [([100, 0], IGLOO), ([10, 10], IGLOO), ([-50, 3], IGLOO)].into();
        let map = Arc::new(Map { rings, starts, ..Default::default() });
        let (common, mut search, mut hands) = (settings(&[]), search(), Hands::default());
        search.begin(plan(1, &map, &[Spread::Rings], &[]), &common, &mut hands);
        search.work(soon(), &common, &mut hands);
        assert_eq!(hands.changes.last().and_then(|(_, change)| found(change)), Some((160, 160, 1, 4)));
        // The compass stays on Searching.
        let (empty, mut hands) = (Arc::new(Map::default()), Hands::default());
        search.begin(plan(2, &empty, &[Spread::Rings, SPREAD], &[]), &common, &mut hands);
        search.work(soon(), &common, &mut hands);
        assert!(hands.changes.is_empty() && search.is_idle());
    }

    #[test]
    fn stopped_among_rings_it_still_gives_what_it_had() {
        let map = Arc::new(Map { rings: vec![[10, 10]; 9], starts: [([10, 10], IGLOO)].into(), ..Default::default() });
        let (common, mut search, mut hands) = (settings(&[]), search(), Hands::default());
        search.begin(plan(1, &map, &[Spread::Rings], &[]), &common, &mut hands);
        let worker = search.running[0];
        let mut taken = search.workers.remove(&worker).unwrap();
        assert!(search.step(&mut taken, &common, &mut hands));
        search.workers.insert(worker, taken);
        search.stop_and_clear();
        search.work(soon(), &common, &mut hands);
        assert_eq!(hands.changes.last().and_then(|(_, change)| found(change)), Some((160, 160, 1, 1)));
    }

    #[test]
    fn anything_else_is_searched_in_a_spiral() {
        let map = Arc::new(Map { starts: [([6, -8], IGLOO)].into(), ..Default::default() });
        let (common, mut search, mut hands) = (settings(&[]), search(), Hands::default());
        search.begin(plan(1, &map, &[Spread::Other], &[]), &common, &mut hands);
        search.work(soon(), &common, &mut hands);
        let asked = map.asked.lock().unwrap().clone();
        let spiral = [[6, -7], [6, -8], [7, -8], [7, -7], [7, -6], [6, -6], [5, -6], [5, -7], [5, -8], [5, -9]];
        assert_eq!(asked, spiral[..2]);
        let last = Change::Found {
            structure: IGLOO.into(),
            is_group: false,
            x: 96,
            z: -128,
            before: vec![[96, 0, -128]],
            samples: 1,
            display: true,
            durability: 0,
        };
        assert_eq!(hands.changes, [(1, last)]);
        let map = Arc::new(Map::default());
        let common = settings(&[("maxSamples", "10")]);
        search.begin(plan(2, &map, &[Spread::Other], &[]), &common, &mut hands);
        search.work(soon(), &common, &mut hands);
        assert_eq!(*map.asked.lock().unwrap(), spiral);
    }

    #[test]
    fn a_new_search_stops_everybody_elses() {
        let map = Arc::new(Map::default());
        let (common, mut search, mut hands) = (settings(&[("maxSamples", "30")]), search(), Hands::default());
        search.begin(plan(1, &map, &[SPREAD], &[]), &common, &mut hands);
        search.begin(plan(2, &map, &[SPREAD, Spread::Other], &[]), &common, &mut hands);
        assert_eq!(search.running.len(), 2);
        search.work(soon(), &common, &mut hands);
        // The first compass hears nothing any more. The second had two ways to search, one after the other.
        let ends: Vec<_> = hands.changes.iter().filter(|(_, change)| !matches!(change, Change::Radius(_))).collect();
        assert!(matches!(ends[..], [(2, Change::NotFound { samples: 30, .. })]));
        assert_eq!(map.asked.lock().unwrap().len(), 60);
    }

    #[test]
    fn without_anything_to_search_it_fails_at_once() {
        let map = Arc::new(Map::default());
        let (mut search, mut hands) = (search(), Hands::default());
        let nothing = (1, Change::NotFound { structure: "a:asked".into(), radius: 0, samples: 0 });
        search.begin(plan(1, &map, &[], &[]), &settings(&[]), &mut hands);
        assert_eq!(std::mem::take(&mut hands.changes), std::slice::from_ref(&nothing));
        search.begin(plan(1, &map, &[SPREAD, Spread::Rings], &[]), &settings(&[("maxRadius", "0")]), &mut hands);
        assert_eq!(hands.changes, [nothing]);
        assert!(search.is_idle());
    }

    #[test]
    fn a_compass_that_is_gone_hears_nothing() {
        let map = Arc::new(Map::default());
        let (common, mut search, mut hands) = (settings(&[("maxSamples", "9")]), search(), Hands::default());
        search.begin(plan(1, &map, &[SPREAD, SPREAD], &[]), &common, &mut hands);
        hands.lost.insert(1);
        search.work(soon(), &common, &mut hands);
        assert!(hands.changes.is_empty() && search.is_idle());
        assert_eq!(map.asked.lock().unwrap().len(), 9);
    }

    #[test]
    fn no_time_means_no_work_and_the_settings_count_at_once() {
        let map = Arc::new(Map::default());
        let (mut search, mut hands) = (search(), Hands::default());
        search.begin(plan(1, &map, &[SPREAD], &[]), &settings(&[]), &mut hands);
        search.work(Instant::now(), &settings(&[]), &mut hands);
        assert!(map.asked.lock().unwrap().is_empty() && !search.is_idle());
        // Too many found before: nothing is looked at.
        search.work(soon(), &settings(&[("maxSamples", "0")]), &mut hands);
        assert!(map.asked.lock().unwrap().is_empty() && search.is_idle());
        assert!(matches!(hands.changes[..], [(1, Change::NotFound { samples: 0, .. })]));
    }
}
