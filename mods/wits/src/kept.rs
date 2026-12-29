//! What Java still has in memory of the ground, and what it has put away.
//!
//! A structure start answers with another box once it was saved and read back (`search::read_back`). Java also makes the
//! starts of ground nobody has been to, for nothing but an answer, and saves those. Horizon doesn't, so this mod keeps a
//! list of them, one file for each dimension. With `[regions]` on a chunk can be in memory where the one who answers
//! can't look: which chunks are is noted here as they come and go.
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::search::REACH;

/// Ticks until Java has put away the starts it only made to answer a question.
const KEPT: i64 = 4;
/// How far around a chunk that is wanted in full Java keeps others in memory (`ChunkLevel.RADIUS_AROUND_FULL_CHUNK`).
const STARTS: i32 = 11;
/// Ticks a teleported player may need until Horizon wants the ground around them. Java wants it at once. Across regions it
/// took 6 to 9.
const ON_THE_WAY: i64 = 20;

/// Ground nobody has made, whose starts Java made to answer a question, then saved.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    chunk: (i32, i32),
    reach: i32,
    since: i64,
    /// Whether it is known which of these chunks somebody came for before Java put them away.
    settled: bool,
    /// Chunks of it whose starts Java had saved before, so that they are read back whoever comes.
    back: Vec<(i32, i32)>,
}

impl Asked {
    fn read(line: &str) -> Option<Self> {
        let mut numbers = line.split(' ').map(str::parse::<i32>);
        let mut next = || numbers.next()?.ok();
        // Long put away: the server has stopped since.
        Some(Self { chunk: (next()?, next()?), reach: next()?, since: i64::MIN / 2, settled: true, back: Vec::new() })
    }
}

/// One dimension's list.
#[derive(Default)]
struct Answers {
    asked: Vec<Asked>,
    /// Chunks of it that stayed in Java's memory, because somebody came for them at once.
    held: HashSet<(i32, i32)>,
}

/// By the dimension's folder, which tells worlds apart too.
static ASKED: Mutex<Option<HashMap<PathBuf, Answers>>> = Mutex::new(None);
/// Whether any list may have something that isn't settled, so that the usual tick only looks here.
static UNSETTLED: AtomicBool = AtomicBool::new(false);

/// The newest tick any region has told.
static NOW: AtomicI64 = AtomicI64::new(0);
/// The server's view distance: how far around a player Java wants chunks in full.
static VIEW: AtomicI32 = AtomicI32::new(0);

/// The tick it is for all regions. Each has a clock of its own, and the one that answers can be some ticks behind the one
/// a player comes to, so the time of one can't be held against that of another.
pub fn now(here: i64) -> i64 {
    NOW.fetch_max(here, Ordering::Relaxed).max(here)
}

/// Called at the start of every tick by whoever ticks a dimension. Gives the tick it is for all regions.
pub fn tick(here: i64, view: i32) -> i64 {
    VIEW.store(view, Ordering::Relaxed);
    now(here)
}

/// A player who was teleported and hasn't arrived yet.
struct Coming {
    dimension: String,
    chunk: (i32, i32),
    since: i64,
}

static COMING: Mutex<Vec<Coming>> = Mutex::new(Vec::new());

/// A player is teleported to a place now. In Java they are there at once, so the ground counts as wanted from here on.
pub fn comes(dimension: &str, [x, _, z]: [f64; 3]) {
    let chunk = ((x.floor() as i32) >> 4, (z.floor() as i32) >> 4);
    let since = NOW.load(Ordering::Relaxed);
    let mut coming = COMING.lock().unwrap_or_else(PoisonError::into_inner);
    coming.retain(|c| since - c.since <= ON_THE_WAY && (c.chunk != chunk || c.dimension != dimension));
    coming.push(Coming { dimension: dimension.to_owned(), chunk, since });
}

/// The chunks in `dimension` somebody is on the way to. Once the game wants the ground itself, they are there.
fn on_the_way(dimension: &str, now: i64, full: &impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
    let mut coming = COMING.lock().unwrap_or_else(PoisonError::into_inner);
    coming.retain(|c| now - c.since <= ON_THE_WAY && (c.dimension != dimension || !full(c.chunk.0, c.chunk.1)));
    coming.iter().filter(|c| c.dimension == dimension).map(|c| c.chunk).collect()
}

fn list(folder: &Path) -> PathBuf {
    folder.join("data/wits-asked.txt")
}

fn with_asked<R>(folder: &Path, act: impl FnOnce(&mut Answers) -> R) -> R {
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let here = asked.get_or_insert_default().entry(folder.to_owned()).or_insert_with(|| {
        let saved = std::fs::read_to_string(list(folder)).unwrap_or_default();
        Answers { asked: saved.lines().filter_map(Asked::read).collect(), held: HashSet::new() }
    });
    act(here)
}

/// Java makes the starts up to `reach` chunks around `chunk` now, for nothing but an answer. It had those of `back` already.
pub fn asked_about(folder: &Path, chunk: (i32, i32), reach: i32, since: i64, back: Vec<(i32, i32)>) {
    with_asked(folder, |Answers { asked, .. }| {
        if asked.iter().any(|a| a.chunk == chunk && a.reach >= reach) {
            return;
        }
        asked.push(Asked { chunk, reach, since, settled: false, back });
        UNSETTLED.store(true, Ordering::Release);
        let file = list(folder);
        let write = || {
            std::fs::create_dir_all(folder.join("data"))?;
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&file)?;
            writeln!(file, "{} {} {reach}", chunk.0, chunk.1)
        };
        if let Err(error) = write() {
            eprintln!("[wits] couldn't write {}: {error}", file.display());
        }
    });
}

/// Called every tick by whoever ticks a dimension. Java keeps the starts it made for an answer when somebody comes for that
/// ground, or for ground near it, before they are put away. `full` says whether a chunk is wanted in full.
pub fn settle(folder: &Path, dimension: &str, now: i64, full: impl Fn(i32, i32) -> bool) {
    if !UNSETTLED.load(Ordering::Acquire) {
        return;
    }
    let mut lists = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(lists) = lists.as_mut() else { return };
    let coming = on_the_way(dimension, now, &full);
    let view = VIEW.load(Ordering::Relaxed);
    let full = |x: i32, z: i32| full(x, z) || coming.iter().any(|at| (at.0 - x).abs().max((at.1 - z).abs()) <= view);
    if let Some(Answers { asked, held }) = lists.get_mut(folder) {
        for a in asked.iter_mut().filter(|a| !a.settled && now - a.since >= KEPT - 1) {
            // Regions of one dimension each look for themselves, so it stays open for a moment.
            a.settled = now - a.since > KEPT;
            let around = a.reach + STARTS;
            let (x, z) = a.chunk;
            let square = |by: i32| (x - by..=x + by).flat_map(move |x| (z - by..=z + by).map(move |z| (x, z)));
            let wanted: Vec<_> = square(around).filter(|&(x, z)| full(x, z)).collect();
            held.extend(square(a.reach).filter(|c| {
                !a.back.contains(c) && wanted.iter().any(|w| (w.0 - c.0).abs().max((w.1 - c.1).abs()) <= STARTS)
            }));
        }
    }
    let open = lists.values().any(|list| list.asked.iter().any(|a| !a.settled));
    UNSETTLED.store(open, Ordering::Release);
}

/// Whether Java made the starts of `chunk` for an earlier question and has put them away since.
pub fn left(folder: &Path, chunk: (i32, i32), now: i64) -> bool {
    let near = |a: &Asked| (a.chunk.0 - chunk.0).abs().max((a.chunk.1 - chunk.1).abs()) <= a.reach;
    with_asked(folder, |Answers { asked, held }| {
        !held.contains(&chunk) && asked.iter().any(|a| near(a) && now - a.since >= KEPT)
    })
}

/// What is known of the starts of one chunk. Java makes them when a chunk up to [`REACH`] away is made, long before anybody
/// is there, and puts them away once no chunk that near is in memory any more.
#[derive(Clone, Copy, Default)]
struct Starts {
    /// How many chunks in memory are near enough to keep them there.
    near: u16,
    /// Whether they were in memory since the server started.
    made: bool,
    /// Whether they were put away in between, so that what is in memory now was read back.
    back: bool,
    /// Whether the chunk itself was made since the server started.
    new: bool,
    /// The tick the last chunk that was near enough went.
    gone: i64,
}

/// Chunks on each side of a tile of [`Starts`].
const TILE: i32 = 32;
/// Ticks nothing may be near before the starts count as put away. A teleport or a region that hands its ground on lets go
/// of the old ground some ticks before it has the new. In Java there is no moment in between.
const LET_GO: i64 = 20;

/// What is in memory of one dimension.
#[derive(Default)]
struct Level {
    /// The chunks, and whether each was made since the server started.
    chunks: HashMap<(i32, i32), bool>,
    tiles: HashMap<(i32, i32), Box<[Starts]>>,
}

impl Level {
    fn starts(&self, (x, z): (i32, i32)) -> Starts {
        let tile = self.tiles.get(&(x.div_euclid(TILE), z.div_euclid(TILE)));
        tile.map_or_else(Starts::default, |tile| tile[(x.rem_euclid(TILE) + z.rem_euclid(TILE) * TILE) as usize])
    }

    /// Calls `change` for every chunk up to `reach` around one.
    fn around(&mut self, (x, z): (i32, i32), reach: i32, mut change: impl FnMut(&mut Starts)) {
        for tx in (x - reach).div_euclid(TILE)..=(x + reach).div_euclid(TILE) {
            for tz in (z - reach).div_euclid(TILE)..=(z + reach).div_euclid(TILE) {
                let new = || vec![Starts::default(); (TILE * TILE) as usize].into_boxed_slice();
                let tile = self.tiles.entry((tx, tz)).or_insert_with(new);
                let span = |at: i32, tile: i32| (at - reach - tile * TILE).max(0)..=(at + reach - tile * TILE).min(TILE - 1);
                for row in span(z, tz) {
                    let (from, to) = span(x, tx).into_inner();
                    tile[(from + row * TILE) as usize..=(to + row * TILE) as usize].iter_mut().for_each(&mut change);
                }
            }
        }
    }
}

/// The dimensions.
static LOADED: Mutex<Option<HashMap<String, Level>>> = Mutex::new(None);

pub fn came(dimension: &str, [x, z]: [i32; 2], new: bool) {
    let now = NOW.load(Ordering::Relaxed);
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    let loaded = loaded.get_or_insert_default();
    // The name is only copied for the first chunk of a dimension.
    if !loaded.contains_key(dimension) {
        loaded.insert(dimension.to_owned(), Level::default());
    }
    let Some(level) = loaded.get_mut(dimension) else { return };
    if new {
        level.around((x, z), 0, |starts| starts.new = true);
    }
    if level.chunks.insert((x, z), new).is_none() {
        level.around((x, z), REACH, |starts| {
            if starts.near == 0 {
                starts.back |= starts.made && now - starts.gone > LET_GO;
                starts.made = true;
            }
            starts.near += 1;
        });
    }
}

pub fn went(dimension: &str, [x, z]: [i32; 2]) {
    let now = NOW.load(Ordering::Relaxed);
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(level) = loaded.as_mut().and_then(|loaded| loaded.get_mut(dimension)) else { return };
    if level.chunks.remove(&(x, z)).is_some() {
        level.around((x, z), REACH, |starts| {
            starts.near -= 1;
            starts.gone = now;
        });
    }
}

/// Whether the starts of a chunk that Java has in memory now were read back. `saved` says whether a chunk is in the save.
pub fn read_back(dimension: &str, (x, z): (i32, i32), saved: impl Fn(i32, i32) -> bool) -> bool {
    let near = {
        let loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
        let level = loaded.as_ref().and_then(|loaded| loaded.get(dimension));
        let here = level.map_or_else(Starts::default, |level| level.starts((x, z)));
        // Nothing is near any more: they are put away, also when the save doesn't have the ground yet.
        if here.back || here.made && here.near == 0 {
            return true;
        }
        // Made with ground nearby. While they are in memory, only ground from before the server started tells that they
        // were saved then: what was made since came with them.
        let old = |at| here.near == 0 || !level.is_some_and(|level| level.starts(at).new);
        let near = (-REACH..=REACH).flat_map(|dx| (-REACH..=REACH).map(move |dz| (x + dx, z + dz)));
        near.filter(|at| old(*at)).collect::<Vec<_>>()
    };
    near.into_iter().any(|(x, z)| saved(x, z))
}

/// The world is closed: nothing of it is in memory, and its lists are read again when it opens.
pub fn closed() {
    *LOADED.lock().unwrap_or_else(PoisonError::into_inner) = None;
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = None;
    COMING.lock().unwrap_or_else(PoisonError::into_inner).clear();
    NOW.store(0, Ordering::Relaxed);
}

thread_local! {
    static SENT_ALONG: Cell<bool> = const { Cell::new(false) };
}

/// Notes whether the command this thread runs now is one of this mod's.
pub fn set_sent_along(ours: bool) {
    SENT_ALONG.set(ours);
}

pub fn sent_along() -> bool {
    SENT_ALONG.get()
}

/// Whether some region has the chunk in memory, and then whether it was made since the server started.
pub fn loaded(dimension: &str, chunk: (i32, i32)) -> Option<bool> {
    let loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    loaded.as_ref()?.get(dimension)?.chunks.get(&chunk).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests share the lists, and one empties them.
    static ONE: Mutex<()> = Mutex::new(());

    #[test]
    fn ground_asked_about_is_put_away_and_stays_so() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let base = std::env::temp_dir().join(format!("wits-{}", std::process::id()));
        let (here, there) = (base.join("a"), base.join("b"));
        asked_about(&here, (100, -100), 8, 50, Vec::new());
        assert!(!left(&here, (108, -92), 50), "still loaded");
        assert!(left(&here, (108, -92), 54));
        assert!(!left(&here, (109, -100), 54), "too far");
        assert!(!left(&there, (100, -100), 54), "another world");
        asked_about(&here, (100, -100), 8, 90, Vec::new());
        assert!(left(&here, (100, -100), 91), "asking again brings nothing back");
        closed();
        assert!(left(&here, (108, -92), 0), "still known after a restart");
        assert_eq!(std::fs::read_to_string(list(&here)).unwrap(), "100 -100 8\n");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn ground_somebody_comes_for_at_once_stays() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let base = std::env::temp_dir().join(format!("wits-at-once-{}", std::process::id()));
        asked_about(&base, (0, 0), 0, 50, Vec::new());
        asked_about(&base, (40, 0), 0, 50, Vec::new());
        for now in 51..60 {
            settle(&base, "a", now, |x, z| (x, z) == (11, -3));
        }
        assert!(!left(&base, (0, 0), 60));
        assert!(left(&base, (40, 0), 60));
        // Somebody who comes later finds it put away.
        asked_about(&base, (80, 0), 0, 60, Vec::new());
        settle(&base, "a", 70, |_, _| false);
        settle(&base, "a", 71, |x, z| (x, z) == (80, 0));
        assert!(left(&base, (80, 0), 71));
        closed();
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn ground_a_teleported_player_is_on_the_way_to_stays() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let base = std::env::temp_dir().join(format!("wits-on-the-way-{}", std::process::id()));
        let nobody = |_: i32, _: i32| false;
        let comes_at = |dimension: &str, x: i32, now: i64| {
            tick(now, 10);
            comes(dimension, [f64::from(x * 16) + 0.5, 64.0, 0.5]);
        };
        let later = |from: i64| (from..from + 10).for_each(|now| settle(&base, "a", now, nobody));
        // Asked first, then somebody is sent there, and Horizon needs longer than Java keeps the ground.
        asked_about(&base, (0, 0), 0, 50, Vec::new());
        comes_at("a", 5, 52);
        later(51);
        assert!(!left(&base, (0, 0), 61));
        // The other way round.
        comes_at("a", 100, 70);
        asked_about(&base, (100, 0), 0, 71, Vec::new());
        later(72);
        assert!(!left(&base, (100, 0), 82));
        // Its start was saved before, with the ground beside it: coming at once doesn't make it new again.
        asked_about(&base, (150, 0), 0, 90, vec![(150, 0)]);
        comes_at("a", 150, 91);
        later(91);
        assert!(left(&base, (150, 0), 100));
        // Sent out of reach, to another dimension, or too long after the question.
        for (i, (dimension, x, sent)) in [("a", 22, 101), ("b", 0, 101), ("a", 0, 108)].into_iter().enumerate() {
            let at = 200 * (i as i32 + 1);
            asked_about(&base, (at, 0), 0, 100, Vec::new());
            for now in 101..112 {
                if now == sent {
                    comes_at(dimension, at + x, now);
                }
                settle(&base, "a", now, nobody);
            }
            assert!(left(&base, (at, 0), 112), "{dimension} {x} {sent}");
        }
        // Who has arrived is no longer on the way: only what the game itself wants counts.
        comes_at("a", 900, 200);
        assert_eq!(on_the_way("a", 201, &nobody).len(), 1);
        assert_eq!(on_the_way("a", 202, &|x, _| x == 900).len(), 0);
        assert_eq!(on_the_way("a", 203, &nobody).len(), 0);
        closed();
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_spoilt_list_is_no_trouble() {
        assert_eq!(Asked::read("1 2"), None);
        assert_eq!(Asked::read("a 2 3"), None);
        assert_eq!(Asked::read(""), None);
        assert_eq!(Asked::read("-1 2 3").map(|a| (a.chunk, a.reach)), Some(((-1, 2), 3)));
    }

    #[test]
    fn starts_beside_visited_ground_are_read_back() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        closed();
        let village = (0, 0);
        let empty = |_: i32, _: i32| false;
        // Somebody walks past at the edge, leaves, and comes to the village itself much later.
        for (x, back) in [(REACH, true), (REACH + 1, false), (-REACH, true)] {
            tick(100, 4);
            came("a", [x, 3], true);
            assert!(!read_back("a", (x, 3), empty), "{x}");
            went("a", [x, 3]);
            assert_eq!(read_back("a", village, empty), back, "{x}, once they left");
            tick(100 + LET_GO + 1, 4);
            came("a", [0, 0], true);
            assert_eq!(read_back("a", village, empty), back, "{x}");
            assert!(!read_back("b", village, empty));
            closed();
        }
        // Straight there: something was near all the time, or as good as.
        tick(100, 4);
        came("a", [REACH, 0], true);
        went("a", [REACH, 0]);
        tick(100 + LET_GO, 4);
        came("a", [0, 0], true);
        assert!(!read_back("a", village, empty));
        // Its own ground, or ground made with it, is saved while somebody is still there.
        assert!(!read_back("a", village, |x, z| [(0, 0), (REACH, 0)].contains(&(x, z))));
        // Ground from before the server started.
        assert!(read_back("a", village, |x, z| (x, z) == (-REACH, REACH)));
        assert!(!read_back("a", village, |x, z| (x, z) == (-REACH, REACH + 1)));
        closed();
    }

    #[test]
    fn chunks_are_known_while_they_are_in_memory() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        came("a", [1, 2], true);
        came("a", [3, 4], false);
        assert_eq!(loaded("a", (1, 2)), Some(true));
        assert_eq!(loaded("a", (3, 4)), Some(false));
        assert_eq!(loaded("b", (1, 2)), None);
        went("a", [1, 2]);
        assert_eq!(loaded("a", (1, 2)), None);
        closed();
        assert_eq!(loaded("a", (3, 4)), None);
    }
}
