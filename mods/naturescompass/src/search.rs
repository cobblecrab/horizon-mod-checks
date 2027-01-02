//! Looking for a biome (`BiomeSearchWorker`): in a square spiral out from the player, a bit each tick.
use crate::ground::Ground;
use crate::hud::distance;
use crate::parts::Outcome;
use crate::settings::Common;
use crate::turns::Work;
use std::hash::{BuildHasher, RandomState};

/// `getBiomeSize`.
const BIOME_SIZE: i32 = 4;

/// `Mth.outFromOrigin`: `origin`, then in steps up and down from it in turn.
fn out_from(origin: i32, low: i32, high: i32, step: i32) -> Vec<i32> {
    let origin = origin.clamp(low, high);
    let mut out = Vec::new();
    let mut at = origin;
    loop {
        let far = (origin - at).abs();
        if origin - far < low && origin + far > high {
            return out;
        }
        out.push(at);
        let below = at <= origin;
        let down = origin - far - if below { step } else { 0 };
        let up = origin + far + step;
        at = if (!below || up > high) && down >= low { down } else { up };
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The first sample is where the player stands.
    Here,
    North,
    East,
    South,
    West,
}

/// A place with the right biome, held next to the places found before: is it another one, or the same biome again?
struct Candidate {
    place: [i32; 3],
    /// Which earlier place it is held next to, which sample on the line between them, out of how many, and how many of the
    /// last ones were another biome.
    earlier: usize,
    sample: i32,
    samples: i32,
    others: i32,
}

/// What a search tells the compass.
#[derive(Clone, Debug, PartialEq)]
pub enum Tell {
    Radius(i32),
    Ended(Outcome),
}

pub struct Search {
    /// Its name in the log.
    pub id: String,
    biome: String,
    ground: Ground,
    start: [i32; 3],
    heights: Vec<i32>,
    space: i32,
    max_samples: i32,
    max_radius: i32,
    at: [i32; 2],
    way: Way,
    length: i32,
    next_length: i32,
    samples: i32,
    /// How many times 500 blocks out it was when it last told the compass.
    told: i32,
    found_before: Vec<[i32; 3]>,
    candidate: Option<Candidate>,
    finished: bool,
    /// What the compass has yet to hear.
    pub tells: Vec<Tell>,
}

impl Search {
    /// Without room to search it fails at once.
    pub fn new(ground: Ground, biome: String, start: [i32; 3], found_before: Vec<[i32; 3]>, settings: &Common) -> Self {
        let [low, high] = ground.heights;
        let space = settings.sample_space_modifier.wrapping_mul(BIOME_SIZE);
        let hash = RandomState::new().hash_one(&biome) as u32;
        let mut search = Self {
            id: format!("{hash:08x}"),
            biome,
            heights: out_from(start[1], low + 1, high, 64),
            ground,
            start,
            space,
            max_samples: settings.max_samples,
            max_radius: settings.radius_modifier.wrapping_mul(BIOME_SIZE),
            at: [start[0], start[2]],
            way: Way::Here,
            length: 0,
            next_length: space,
            samples: 0,
            told: 0,
            found_before,
            candidate: None,
            finished: false,
            tells: Vec::new(),
        };
        if search.max_radius > 0 && space > 0 {
            search.log(&format!(
                "Starting search: {space} sample space, {} max samples, {} max radius, {} previous locations",
                search.max_samples,
                search.max_radius,
                search.found_before.len()
            ));
        } else {
            search.fail();
        }
        search
    }

    pub fn biome(&self) -> &str {
        &self.biome
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    fn log(&self, text: &str) {
        say!("[naturescompass] BiomeSearchWorker {}: {text}", self.id);
    }

    fn log_end(&self, how: &str) {
        self.log(&format!("Search {how}: {} radius, {} samples", self.radius(), self.samples));
    }

    fn radius(&self) -> i32 {
        distance(self.start, self.at[0], self.at[1])
    }

    /// The first height at which the ground at `x`, `z` has the biome.
    fn height_with_biome(&self, x: i32, z: i32) -> Option<i32> {
        let places: Vec<_> = self.heights.iter().map(|y| [x >> 2, y >> 2, z >> 2]).collect();
        let at = self.ground.biomes.at(&places).iter().position(|biome| biome.as_ref() == Some(&self.biome))?;
        Some(self.heights[at])
    }

    fn succeed(&mut self) {
        self.log_end("succeeded");
        let [x, z] = self.at;
        self.tells.push(Tell::Ended(Outcome::Found { x, z, places: self.found_before.clone(), samples: self.samples }));
        self.finished = true;
    }

    fn fail(&mut self) {
        self.log_end("failed");
        self.tells.push(Tell::Ended(Outcome::NotFound { radius: self.radius() / 500 * 500, samples: self.samples }));
        self.finished = true;
    }

    /// On purpose: here the original's search ends without a word, and its compass says Searching for ever (B43).
    fn fail_if_over(&mut self) {
        if !self.finished && !self.has_work() {
            self.fail();
        }
    }

    /// Another search began, or a compass was emptied.
    pub fn stop(&mut self) {
        self.log_end("stopped");
        self.finished = true;
    }

    fn finish_sample(&mut self) {
        self.samples += 1;
        self.length = self.length.wrapping_add(self.space);
        if self.length >= self.next_length {
            if self.way != Way::Here {
                self.next_length = self.next_length.wrapping_add(self.space);
            }
            self.way = match self.way {
                Way::Here | Way::West => Way::North,
                Way::North => Way::East,
                Way::East => Way::South,
                Way::South => Way::West,
            };
            self.length = 0;
        }
        let far = self.radius() / 500;
        if self.radius() > 500 && far > self.told {
            self.tells.push(Tell::Radius(far * 500));
            self.told = far;
        }
    }

    /// One step of holding the candidate next to an earlier place. With enough of other biomes on the line between them
    /// they aren't the same place.
    fn check(&mut self, mut candidate: Candidate) {
        let Some(&earlier) = self.found_before.get(candidate.earlier) else {
            self.found_before.push(candidate.place);
            self.succeed();
            return;
        };
        let [dx, dz] = [0, 2].map(|i| candidate.place[i].wrapping_sub(earlier[i]));
        if candidate.sample == 0 {
            let far = (f64::from(dx.wrapping_mul(dx)) + f64::from(dz.wrapping_mul(dz))).sqrt();
            if far <= f64::from(self.space.wrapping_mul(2)) {
                self.finish_sample();
                return;
            }
            candidate.samples = (far / f64::from(self.space)) as i32;
            candidate.others = 0;
            candidate.sample = 1;
        } else if candidate.sample >= candidate.samples {
            self.finish_sample();
            return;
        } else {
            let along = f64::from(candidate.sample) / f64::from(candidate.samples);
            let [x, z] = [(earlier[0], dx), (earlier[2], dz)].map(|(from, by)| (f64::from(from) + f64::from(by) * along) as i32);
            candidate.others = if self.height_with_biome(x, z).is_some() { 0 } else { candidate.others + 1 };
            if candidate.others >= (candidate.samples / 4).clamp(1, 10) {
                candidate.earlier += 1;
                candidate.sample = 0;
                candidate.others = 0;
            } else {
                candidate.sample += 1;
            }
        }
        self.candidate = Some(candidate);
    }
}

impl Work for Search {
    fn has_work(&self) -> bool {
        !self.finished && self.radius() <= self.max_radius && self.samples <= self.max_samples
    }

    fn do_work(&mut self) -> bool {
        // Also when it was stopped: the original takes this one step more.
        if let Some(candidate) = self.candidate.take() {
            self.check(candidate);
            self.fail_if_over();
            return !self.finished;
        }
        if self.has_work() {
            let [x, z] = &mut self.at;
            match self.way {
                Way::Here => {}
                Way::North => *z = z.wrapping_sub(self.space),
                Way::East => *x = x.wrapping_add(self.space),
                Way::South => *z = z.wrapping_add(self.space),
                Way::West => *x = x.wrapping_sub(self.space),
            }
            let [x, z] = self.at;
            if let Some(y) = self.height_with_biome(x, z) {
                if self.found_before.is_empty() {
                    self.found_before.push([x, y, z]);
                    self.succeed();
                    return false;
                }
                self.candidate = Some(Candidate { place: [x, y, z], earlier: 0, sample: 0, samples: 0, others: 0 });
                self.fail_if_over();
                return !self.finished;
            }
            self.finish_sample();
        }
        if self.has_work() {
            return true;
        }
        if !self.finished {
            self.fail();
        }
        false
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::ground::Biomes;
    use std::sync::Arc;

    fn defaults() -> Common {
        crate::settings::parse_common(crate::settings::COMMON_TEXT).0
    }

    /// A world where a rule says which places are forest, by block.
    pub struct Made(pub fn(i32, i32, i32) -> bool);

    impl Biomes for Made {
        fn at(&self, places: &[[i32; 3]]) -> Vec<Option<String>> {
            let name = |&[x, y, z]: &[i32; 3]| if self.0(x * 4, y * 4, z * 4) { "minecraft:forest" } else { "minecraft:plains" };
            places.iter().map(|place| Some(name(place).to_owned())).collect()
        }
    }

    pub fn made(rule: fn(i32, i32, i32) -> bool) -> Ground {
        Ground { biomes: Arc::new(Made(rule)), heights: [-64, 319] }
    }

    fn run(rule: fn(i32, i32, i32) -> bool, before: Vec<[i32; 3]>, settings: &Common) -> Vec<Tell> {
        let mut search = Search::new(made(rule), "minecraft:forest".into(), [0, 70, 0], before, settings);
        while !search.finished() {
            search.do_work();
        }
        search.tells
    }

    fn ended(tells: &[Tell]) -> Outcome {
        match tells.last() {
            Some(Tell::Ended(outcome)) => outcome.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn heights_go_out_from_where_you_stand() {
        // Worked out by hand from `Mth.outFromOrigin`.
        assert_eq!(out_from(70, -63, 319, 64), [70, 134, 6, 198, -58, 262]);
        assert_eq!(out_from(500, -63, 319, 64), [319, 255, 191, 127, 63, -1]);
        assert_eq!(out_from(-100, 1, 255, 64), [1, 65, 129, 193]);
    }

    #[test]
    fn it_goes_round_in_a_spiral() {
        // Each side is one step longer than the last: 1, 2, 3, 4.
        let settings = Common { sample_space_modifier: 1, ..defaults() };
        let mut search = Search::new(made(|_, _, _| false), String::new(), [0, 70, 0], Vec::new(), &settings);
        let places: Vec<_> = (0..10)
            .map(|_| {
                search.do_work();
                search.at.map(|c| c / 4)
            })
            .collect();
        assert_eq!(places, [[0, 0], [0, -1], [1, -1], [2, -1], [2, 0], [2, 1], [2, 2], [1, 2], [0, 2], [-1, 2]]);
    }

    #[test]
    fn the_first_one_counts_at_any_height() {
        let deep = ended(&run(|x, y, _| x >= 300 && y < 0, Vec::new(), &defaults()));
        let Outcome::Found { x, z, places, samples } = deep else { panic!() };
        assert_eq!((x, z), (320, -320));
        assert_eq!(places, [[320, -58, -320]]);
        // Sides of 1 to 9 steps, then 9 to the east.
        assert_eq!(samples, 45 + 9);
    }

    #[test]
    fn it_tells_how_far_it_is_and_gives_up() {
        let settings = Common { radius_modifier: 400, ..defaults() };
        let tells = run(|_, _, _| false, Vec::new(), &settings);
        let radii: Vec<_> = tells.iter().filter(|tell| matches!(tell, Tell::Radius(_))).collect();
        assert_eq!(radii, [&Tell::Radius(500), &Tell::Radius(1000), &Tell::Radius(1500)]);
        assert!(matches!(ended(&tells), Outcome::NotFound { radius: 1500, .. }));
        let few = Common { max_samples: 10, ..defaults() };
        assert_eq!(ended(&run(|_, _, _| false, Vec::new(), &few)), Outcome::NotFound { radius: 0, samples: 11 });
        let none = Common { sample_space_modifier: 0, ..defaults() };
        assert_eq!(run(|_, _, _| true, Vec::new(), &none), [Tell::Ended(Outcome::NotFound { radius: 0, samples: 0 })]);
    }

    #[test]
    fn the_next_one_is_another_forest() {
        // One forest around the player, and one far to the east.
        let rule = |x: i32, _: i32, _: i32| x.abs() < 400 || x > 2000;
        let Outcome::Found { x, places, .. } = ended(&run(rule, vec![[0, 70, 0]], &defaults())) else { panic!() };
        assert_eq!(x, 2048);
        assert_eq!(places.len(), 2);
        // All one forest: there is no other.
        let small = Common { radius_modifier: 200, ..defaults() };
        assert!(matches!(ended(&run(|_, _, _| true, vec![[0, 70, 0]], &small)), Outcome::NotFound { .. }));
    }

    #[test]
    fn a_joined_last_place_says_not_found() {
        // The last place it may look at has the biome, and is joined to the one found before.
        let few = (1..40).map(|max_samples| Common { max_samples, ..defaults() });
        // The last step leaves the circle, onto a place that has the biome.
        let near = (1..40).map(|radius_modifier| Common { radius_modifier, ..defaults() });
        for settings in few.chain(near) {
            // As the server does it: a search without work is taken off the list.
            let mut search = Search::new(made(|_, _, _| true), "minecraft:forest".into(), [0, 70, 0], vec![[0, 70, 0]], &settings);
            while search.has_work() {
                search.do_work();
            }
            assert!(matches!(ended(&search.tells), Outcome::NotFound { .. }));
            assert_eq!(search.tells.iter().filter(|tell| matches!(tell, Tell::Ended(_))).count(), 1);
        }
    }
}
