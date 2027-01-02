// What features and buildings leave behind that isn't a block: what is in a chest, a spawner or a nest, creatures, and
// what happens a moment later. The game shows a feature none of these, so they wait here until their chunk is there. A
// world that stops with half-made land keeps them in a file of its own: `fnr_litho_waiting`.
use ::horizon_core::nbt::{Compound, JavaString, Limits, NamedTag, Tag};
use ::mod_lithostitched::land::At;
use ::std::cell::{Cell, RefCell};
use ::std::collections::{HashMap, HashSet};
use ::std::path::{Path, PathBuf};
use ::std::sync::Mutex;

use super::fnr_litho_engine::lock;
use super::fnr_litho_shapes::Later;

type Key = (String, i32, i32);

/// All that waits for one chunk.
#[derive(Default)]
struct Waiting {
    entities: HashMap<At, Compound>,
    creatures: Vec<Compound>,
    later: Vec<Later>,
    /// Each thing that happens later only once for one place.
    known: HashSet<(bool, String, At)>,
    /// It comes from the file. The chunk may have got it already, before the game stopped without saving this list.
    read: bool,
    /// The chunk itself was finished and saved without what waits for it: the player had left just then.
    finished: bool,
    /// The file has something else for this chunk, or nothing.
    changed: bool,
    /// The file has something for this chunk.
    kept: bool,
}

#[derive(Default)]
struct All {
    /// The world's own folder.
    folder: PathBuf,
    chunks: HashMap<Key, Waiting>,
    /// The chunks that are in the file and that nothing waits for any more.
    gone: Vec<Key>,
    /// What wants to happen in a chunk that may be there or not.
    perhaps: Vec<(String, Later)>,
}

impl All {
    fn remove(&mut self, key: &Key) {
        if self.chunks.remove(key).is_some_and(|waiting| waiting.kept) {
            self.gone.push(key.clone());
        }
    }
}

static ALL: Mutex<Option<All>> = Mutex::new(None);

::std::thread_local! {
    /// Whether this is a thread on which chunks arrive, not one that only makes land.
    static ARRIVES: Cell<bool> = const { Cell::new(false) };
    /// The chunks that something was left for on this thread: a command puts it in a chunk that is there already.
    static FRESH: RefCell<Vec<Key>> = const { RefCell::new(Vec::new()) };
    /// The level whose chunks arrive now, if it isn't the one the game is busy with.
    static ELSEWHERE: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn with<T>(dimension: &str, x: i32, z: i32, change: impl FnOnce(&mut Waiting) -> T) -> T {
    let key = (dimension.to_owned(), x, z);
    if ARRIVES.get() {
        FRESH.with_borrow_mut(|fresh| {
            if fresh.last() != Some(&key) {
                fresh.push(key.clone());
            }
        });
    }
    let mut all = lock(&ALL);
    let waiting = all.get_or_insert_default().chunks.entry(key).or_default();
    waiting.changed = true;
    change(waiting)
}

pub fn creature(dimension: &str, chunk: [i32; 2], creature: Compound) {
    with(dimension, chunk[0], chunk[1], |waiting| {
        // Land that wasn't saved is made again after a crash, with the creatures that are in the file already.
        let same = |other: &Compound| ["id", "Pos"].iter().all(|key| other.get(&(*key).into()) == creature.get(&(*key).into()));
        if !(waiting.read && waiting.creatures.iter().any(same)) {
            waiting.creatures.push(creature);
        }
    });
}

/// Water that has to start flowing.
pub fn flow(dimension: &str, at: At) {
    later(dimension, Later { fluid: true, name: "minecraft:water".to_owned(), at, delay: 5 });
}

pub fn later(dimension: &str, later: Later) {
    with(dimension, later.at[0] >> 4, later.at[2] >> 4, |waiting| {
        if waiting.known.insert((later.fluid, later.name.clone(), later.at)) {
            waiting.later.push(later);
        }
    });
}

/// Stands for the name of a block that has to look around when its chunk is there.
pub const MARK: &str = "lithostitched:mark";

pub fn mark(dimension: &str, at: At) {
    later(dimension, Later { fluid: false, name: MARK.to_owned(), at, delay: 0 });
}

/// Whether this thread puts things in chunks that are there already.
pub fn arrives() -> bool {
    ARRIVES.get()
}

/// Something that happens at once, in a chunk that has a clock. One that's still being made has none, and those right
/// beside it neither. Further away only the game itself knows.
pub fn now(dimension: &str, thing: Later, near: bool) {
    if arrives() {
        later(dimension, thing);
    } else if near {
        no_clock(thing.at);
    } else {
        lock(&ALL).get_or_insert_default().perhaps.push((dimension.to_owned(), thing));
    }
}

/// `LevelTicks.schedule` says this in the log.
pub fn no_clock([x, y, z]: At) {
    ::log::error!("Trying to schedule tick in not loaded position BlockPos{{x={x}, y={y}, z={z}}}");
}

/// What may be about chunks of this level that are there.
pub fn perhaps(dimension: &str) -> Vec<Later> {
    let mut all = lock(&ALL);
    let Some(all) = all.as_mut().filter(|all| !all.perhaps.is_empty()) else { return Vec::new() };
    all.perhaps.extract_if(.., |(there, _)| there == dimension).map(|(_, later)| later).collect()
}

/// Another block came in the place of one that had something in it.
pub fn forget(dimension: &str, at: At) {
    let mut all = lock(&ALL);
    let Some(all) = all.as_mut() else { return };
    if let Some(waiting) = all.chunks.get_mut(&(dimension.to_owned(), at[0] >> 4, at[2] >> 4)) {
        waiting.changed |= waiting.entities.remove(&at).is_some();
    }
}

pub fn put(dimension: &str, at: At, mut entity: Compound) {
    for (key, value) in ["x", "y", "z"].into_iter().zip(at) {
        entity.insert(JavaString::from(key), Tag::Int(value));
    }
    with(dimension, at[0] >> 4, at[2] >> 4, |waiting| waiting.entities.insert(at, entity));
}

pub fn loot(dimension: &str, at: At, kind: &str, table: &str, seed: i64) {
    let mut entity = Compound::new();
    entity.insert(JavaString::from("id"), Tag::String(kind.into()));
    entity.insert(JavaString::from("LootTable"), Tag::String(table.into()));
    entity.insert(JavaString::from("LootTableSeed"), Tag::Long(seed));
    put(dimension, at, entity);
}

pub fn spawner(dimension: &str, at: At, creature: &str) {
    let mut mob = Compound::new();
    mob.insert(JavaString::from("id"), Tag::String(creature.into()));
    let mut data = Compound::new();
    data.insert(JavaString::from("entity"), Tag::Compound(mob));
    let mut entity = Compound::new();
    entity.insert(JavaString::from("id"), Tag::String("minecraft:mob_spawner".into()));
    entity.insert(JavaString::from("SpawnData"), Tag::Compound(data));
    entity.insert(JavaString::from("SpawnPotentials"), Tag::List(Vec::new()));
    put(dimension, at, entity);
}

/// The bees of a nest under a tree.
pub fn bees(dimension: &str, at: At, ticks: &[i32]) {
    let bee = |ticks: &i32| {
        let mut creature = Compound::new();
        creature.insert(JavaString::from("id"), Tag::String("minecraft:bee".into()));
        let mut bee = Compound::new();
        bee.insert(JavaString::from("entity_data"), Tag::Compound(creature));
        bee.insert(JavaString::from("ticks_in_hive"), Tag::Int(*ticks));
        bee.insert(JavaString::from("min_ticks_in_hive"), Tag::Int(600));
        Tag::Compound(bee)
    };
    let mut entity = Compound::new();
    entity.insert(JavaString::from("id"), Tag::String("minecraft:beehive".into()));
    entity.insert(JavaString::from("bees"), Tag::List(ticks.iter().map(bee).collect()));
    put(dimension, at, entity);
}

// ------------------------------------------------------------------------------------------------- the chunk is there

/// The next chunks that arrive are of this level.
pub fn elsewhere(dimension: &str) {
    ELSEWHERE.set(Some(dimension.to_owned()));
}

/// The level whose chunks arrive now, if it's another than the one the game is busy with.
pub fn is_elsewhere() -> Option<String> {
    ARRIVES.set(true);
    ELSEWHERE.take()
}

/// The chunks of this level that a command left something in.
pub fn fresh(dimension: &str) -> Vec<[i32; 2]> {
    let fresh = FRESH.take();
    fresh.into_iter().filter(|key| key.0 == dimension).map(|(_, x, z)| [x, z]).collect()
}

/// What was left for this chunk, if it doesn't have it yet. `new` is a chunk that was made just now.
fn due<'a>(all: &'a mut All, dimension: &str, x: i32, z: i32, new: bool) -> Option<&'a mut Waiting> {
    let key = (dimension.to_owned(), x, z);
    let waiting = all.chunks.get(&key)?;
    if waiting.read && !new && !waiting.finished {
        all.remove(&key);
        return None;
    }
    all.chunks.get_mut(&key)
}

/// What is in the blocks of a chunk that is there now, and its creatures.
pub fn take(dimension: &str, x: i32, z: i32, new: bool) -> (Vec<(At, Compound)>, Vec<Compound>) {
    let mut all = lock(&ALL);
    let Some(all) = all.as_mut().filter(|all| !all.chunks.is_empty()) else { return Default::default() };
    let Some(waiting) = due(all, dimension, x, z, new) else { return Default::default() };
    let found = (waiting.entities.drain().collect(), ::core::mem::take(&mut waiting.creatures));
    // The game asks for the rest when it starts the chunk's own list.
    if waiting.later.is_empty() {
        all.remove(&(dimension.to_owned(), x, z));
    } else {
        waiting.finished = true;
        waiting.changed = true;
    }
    found
}

/// What has to happen in a chunk that is there now.
pub fn take_later(dimension: &str, x: i32, z: i32, new: bool) -> Vec<Later> {
    let mut all = lock(&ALL);
    let Some(all) = all.as_mut().filter(|all| !all.chunks.is_empty()) else { return Vec::new() };
    let Some(waiting) = due(all, dimension, x, z, new) else { return Vec::new() };
    waiting.known.clear();
    let later = ::core::mem::take(&mut waiting.later);
    if waiting.entities.is_empty() && waiting.creatures.is_empty() {
        all.remove(&(dimension.to_owned(), x, z));
    }
    later
}

// ---------------------------------------------------------------------------------------------------------- the file

/// One thing after another: what waits for a chunk when that is saved half made, and that nothing waits for it any more.
/// What comes last about a chunk counts.
const FILE: &str = "data/lithostitched/half_made_land.dat";

/// A world is being opened.
pub fn open(folder: &Path) {
    let file = folder.join(FILE);
    let bytes = match ::std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(error) => {
            if error.kind() != ::std::io::ErrorKind::NotFound {
                ::log::warn!("Lithostitched: can't read {FILE}: {error}");
            }
            Vec::new()
        }
    };
    let chunks = read_all(&bytes);
    // Written again without what no longer counts.
    if !bytes.is_empty() {
        let all: Vec<Tag> = chunks.iter().map(|(key, waiting)| written(key, waiting)).collect();
        let beside = file.with_extension("dat_new");
        let done = if all.is_empty() {
            ::std::fs::remove_file(&file)
        } else {
            ::std::fs::write(&beside, bytes_of(all)).and_then(|()| ::std::fs::rename(&beside, &file))
        };
        if let Err(error) = done {
            ::log::warn!("Lithostitched: can't write {FILE}: {error}");
        }
    }
    *lock(&ALL) = Some(All { folder: folder.to_owned(), chunks, ..All::default() });
}

fn bytes_of(all: Vec<Tag>) -> Vec<u8> {
    let limits = Limits { max_bytes: usize::MAX, max_nodes: usize::MAX, max_depth: 512 };
    let one = |tag| ::horizon_core::nbt::write_named(&NamedTag { name: "".into(), tag }, limits).unwrap_or_default();
    all.into_iter().flat_map(one).collect()
}

/// These half-made chunks are being saved.
pub fn save(dimension: &str, saved: impl IntoIterator<Item = [i32; 2]>) {
    let mut all = lock(&ALL);
    let Some(all) = all.as_mut().filter(|all| !all.folder.as_os_str().is_empty()) else { return };
    if all.chunks.is_empty() && all.gone.is_empty() {
        return;
    }
    let mut news = Vec::new();
    for key in all.gone.drain(..) {
        // Something new may have come for it.
        if !all.chunks.contains_key(&key) {
            news.push(written(&key, &Waiting::default()));
        }
    }
    for [x, z] in saved {
        let key = (dimension.to_owned(), x, z);
        if let Some(waiting) = all.chunks.get_mut(&key).filter(|waiting| waiting.changed) {
            (waiting.changed, waiting.kept) = (false, true);
            news.push(written(&key, waiting));
        }
    }
    if news.is_empty() {
        return;
    }
    let file = all.folder.join(FILE);
    let put = || {
        ::std::fs::create_dir_all(file.parent().unwrap_or(&file))?;
        let mut file = ::std::fs::OpenOptions::new().create(true).append(true).open(&file)?;
        ::std::io::Write::write_all(&mut file, &bytes_of(news))
    };
    if let Err(error) = put() {
        ::log::warn!("Lithostitched: can't write {FILE}: {error}");
    }
}

/// This chunk was finished and is being saved while nobody was near it any more.
pub fn finished(dimension: &str, x: i32, z: i32) {
    if let Some(waiting) = lock(&ALL).as_mut().and_then(|all| all.chunks.get_mut(&(dimension.to_owned(), x, z))) {
        (waiting.finished, waiting.changed) = (true, true);
    }
    save(dimension, [[x, z]]);
}

fn written((dimension, x, z): &Key, waiting: &Waiting) -> Tag {
    let entities = waiting.entities.values().cloned().map(Tag::Compound).collect();
    let creatures = waiting.creatures.iter().cloned().map(Tag::Compound).collect();
    let later = waiting.later.iter().map(|later| {
        let mut one = Compound::new();
        one.insert("fluid".into(), Tag::Byte(later.fluid.into()));
        one.insert("name".into(), Tag::String(later.name.as_str().into()));
        one.insert("at".into(), Tag::IntArray(later.at.to_vec()));
        one.insert("delay".into(), Tag::Int(later.delay));
        Tag::Compound(one)
    });
    let mut chunk = Compound::new();
    chunk.insert("dimension".into(), Tag::String(dimension.as_str().into()));
    chunk.insert("chunk".into(), Tag::IntArray(vec![*x, *z]));
    chunk.insert("finished".into(), Tag::Byte(waiting.finished.into()));
    chunk.insert("block_entities".into(), Tag::List(entities));
    chunk.insert("entities".into(), Tag::List(creatures));
    chunk.insert("ticks".into(), Tag::List(later.collect()));
    Tag::Compound(chunk)
}

fn read_all(mut bytes: &[u8]) -> HashMap<Key, Waiting> {
    let mut chunks = HashMap::new();
    while !bytes.is_empty() {
        // A game that stopped while it wrote leaves half a chunk at the end.
        let Ok((one, length)) = ::horizon_core::nbt::read_named(bytes, Limits::default()) else { break };
        bytes = &bytes[length..];
        let Some((key, waiting)) = read(&one.tag) else { continue };
        if waiting.entities.is_empty() && waiting.creatures.is_empty() && waiting.later.is_empty() {
            chunks.remove(&key);
        } else {
            chunks.insert(key, waiting);
        }
    }
    chunks
}

fn read(tag: &Tag) -> Option<(Key, Waiting)> {
    fn list<'a>(tag: &'a Tag, key: &str) -> &'a [Tag] {
        match tag.get(key) {
            Some(Tag::List(list)) => list,
            _ => &[],
        }
    }
    fn text(tag: &Tag, key: &str) -> Option<String> {
        match tag.get(key)? {
            Tag::String(text) => Some(text.to_string_lossy()),
            _ => None,
        }
    }
    fn whole(tag: &Tag, key: &str) -> Option<i32> {
        match tag.get(key)? {
            Tag::Int(number) => Some(*number),
            Tag::Byte(number) => Some((*number).into()),
            _ => None,
        }
    }
    fn place(tag: &Tag) -> Option<At> {
        Some([whole(tag, "x")?, whole(tag, "y")?, whole(tag, "z")?])
    }
    let compound = |tag: &Tag| match tag {
        Tag::Compound(compound) => Some(compound.clone()),
        _ => None,
    };
    let later = |tag: &Tag| {
        let Tag::IntArray(at) = tag.get("at")? else { return None };
        Some(Later {
            fluid: whole(tag, "fluid")? != 0,
            name: text(tag, "name")?,
            at: at.as_slice().try_into().ok()?,
            delay: whole(tag, "delay")?,
        })
    };
    let Some(Tag::IntArray(at)) = tag.get("chunk") else { return None };
    let &[x, z] = at.as_slice() else { return None };
    let later: Vec<Later> = list(tag, "ticks").iter().filter_map(later).collect();
    let waiting = Waiting {
        entities: list(tag, "block_entities").iter().filter_map(|tag| Some((place(tag)?, compound(tag)?))).collect(),
        creatures: list(tag, "entities").iter().filter_map(compound).collect(),
        known: later.iter().map(|later| (later.fluid, later.name.clone(), later.at)).collect(),
        later,
        read: true,
        finished: whole(tag, "finished").is_some_and(|yes| yes != 0),
        changed: false,
        kept: true,
    };
    Some(((text(tag, "dimension")?, x, z), waiting))
}
