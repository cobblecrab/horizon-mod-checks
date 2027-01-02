// Does this mod's work on the files of a world, before the game reads them. The rules are in the crate (`engine.rs`
// there). This gathers what they need, and keeps what is used again while land is made.
use ::horizon_assets::resource_source::ResourceSource;
use ::horizon_world::loot::PackOverlay;
use ::horizon_world::registry::BlockRegistry;
use ::horizon_world::worldgen::generator::GeneratorData;
use ::horizon_world::worldgen::overrides::WorldgenOverrides;
use ::mod_lithostitched::biomes::{Change, TIMELINES};
use ::mod_lithostitched::engine::{self, Made};
use ::mod_lithostitched::gather::{self, File};
use ::mod_lithostitched::world::{KINDS, World};
use ::mod_lithostitched::serde_json::Value;
use ::std::collections::BTreeMap;
use ::std::hash::{DefaultHasher, Hash, Hasher};
use ::std::path::{Path, PathBuf};
use ::std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use super::fnr_litho_ground::{Maker, Points};
use super::fnr_litho_sampling::Functions;

/// Collections in the game's own list of what a world changes, in which our own things travel along with it. The game
/// doesn't know them and leaves them alone.
const FILES: &str = "lithostitched/files";
const STEMS: &str = "lithostitched/stems";
const FACTS: &str = "lithostitched/facts";

/// The folders this mod reads. The game's own kinds are among them because it leaves out what it can't read itself.
const FOLDERS: [&str; 6] = ["dimension", "dimension_type", "lithostitched", "tags", "timeline", "worldgen"];
/// Those of the game itself that it doesn't put in a collection.
const OWN: [&str; 3] = ["dimension_type", "tags", "timeline"];

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The files of all mods.
static MODS: Mutex<Option<ResourceSource>> = Mutex::new(None);

/// The first thing the game asks of this mod.
pub fn begin(source: &ResourceSource) {
    ::mod_lithostitched::door::leave(data as Answers);
    *lock(&MODS) = Some(source.clone());
}

/// The settings of a world that is being opened, before they are in its folder.
static OPENING: Mutex<Option<(PathBuf, ::horizon_core::nbt::Tag)>> = Mutex::new(None);

pub fn opening(root: &Path, settings: Option<&::horizon_core::nbt::Tag>) {
    if let Some(settings) = settings {
        *lock(&OPENING) = Some((root.to_owned(), settings.clone()));
    }
}

/// Whether this mod wants the text of a file, and it isn't in the game's own collections already.
fn wanted(path: &str) -> bool {
    match gather::file(path) {
        Some(File::Entry(kind, _)) => kind.starts_with("lithostitched/") || kind == "timelines",
        Some(File::Tag(kind, _)) => tag_wanted(&kind) && gather::TAGS.iter().all(|(known, _)| *known != kind),
        None => false,
    }
}

fn tag_wanted(kind: &str) -> bool {
    kind.starts_with("worldgen/") || kind.starts_with("lithostitched/") || ["dimension_type", "entity_type", "timeline"].contains(&kind)
}

/// Asks one of the game's own functions that this mod answers for, so that other mods' changes to it are in the answer.
/// `None` when it's asked in here already: then the game's own goes on.
pub fn with_others<T>(ask: impl FnOnce() -> T) -> Option<T> {
    ::std::thread_local! {
        static ASKING: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKING.replace(true) {
        return None;
    }
    let answer = ask();
    ASKING.set(false);
    Some(answer)
}

/// Puts the files that the world's data packs have for this mod with the rest of what they change.
pub fn add_packs(overrides: &mut WorldgenOverrides, packs: &[&::horizon_client::datapack::DataPack], root: Option<&Path>) {
    let mut number = 0;
    for pack in packs {
        for path in pack.list_kinds(&["lithostitched", "tags", "timeline"]) {
            if !wanted(&path) {
                continue;
            }
            if let Some(text) = pack.read(&path).and_then(|bytes| String::from_utf8(bytes).ok()) {
                // The number keeps them in the order of the packs.
                overrides.set(FILES, &format!("{number:06} {path}"), text);
                number += 1;
            }
        }
    }
    let Some(root) = root else { return };
    let opening = lock(&OPENING).as_ref().filter(|(folder, _)| folder == root).map(|(_, settings)| settings.clone());
    let Some(settings) = opening.or_else(|| ::horizon_client::save::world_gen_settings(root)) else { return };
    if let Some(seed) = ::horizon_client::save::world_gen_seed(&settings) {
        overrides.set(FACTS, "seed", seed.to_string());
    }
    let structures = settings.get("generate_structures").or_else(|| settings.get("generate_features"));
    if structures == Some(&::horizon_core::nbt::Tag::Byte(0)) {
        overrides.set(FACTS, "structures", "false".to_owned());
    }
    let mut stems = overrides.clone();
    ::horizon_client::save::merge_saved_world_gen_dimensions_from(Some(&settings), &mut stems);
    for (id, stem) in stems.entries("dimensions") {
        overrides.set(STEMS, id, stem.to_owned());
    }
}

/// A world with this mod's changes in it.
pub struct Live {
    pub made: Made,
    pub registry: &'static BlockRegistry,
    pub maker: Arc<Maker>,
    pub functions: Functions,
    pub data: Mutex<Weak<GeneratorData>>,
    /// The dimensions, for the generator that answers questions about land that isn't there yet.
    pub stems: BTreeMap<String, Value>,
    /// Whether the world has structures.
    pub structures: bool,
    pub structures_kept: super::fnr_litho_structures::Kept,
}

struct Entry {
    dir: PathBuf,
    asked: WorldgenOverrides,
    /// What the game reads instead.
    ours: WorldgenOverrides,
    live: Arc<Live>,
}

/// The newest last. A world's pieces hold on to it by themselves.
static WORLDS: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
const MOST: usize = 3;

/// The world a piece belongs to. `None` for one that is only read to see whether it can be.
pub fn world(key: &str) -> Option<Arc<Live>> {
    lock(&WORLDS).iter().rev().find(|entry| entry.live.made.world.key == key).map(|entry| entry.live.clone())
}

/// The world that a generator was made for.
pub fn of(data: &Arc<GeneratorData>) -> Option<Arc<Live>> {
    let worlds = lock(&WORLDS);
    let same = |entry: &&Entry| lock(&entry.live.data).upgrade().is_some_and(|other| Arc::ptr_eq(&other, data));
    worlds.iter().rev().find(same).map(|entry| entry.live.clone())
}

pub fn key_of(value: &Value) -> Option<Arc<Live>> {
    world(value["world"].as_str()?)
}

fn bundle(dir: &Path, name: &str) -> BTreeMap<String, String> {
    let bytes = ::std::fs::read(dir.join(format!("{name}.json"))).unwrap_or_default();
    ::mod_lithostitched::serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Everything the world is made from, before this mod changes anything.
fn gathered(dir: &Path, overrides: &WorldgenOverrides) -> World {
    let mut world = World::default();
    let root = dir.parent().unwrap_or(dir);
    let prepared = KINDS.iter().map(|(_, bundle)| *bundle).chain(gather::TAGS.iter().map(|(_, bundle)| *bundle));
    for name in prepared {
        let mut entries = bundle(dir, name);
        entries.retain(|id, _| !overrides.hides(name, id));
        world.add_prepared(name, entries);
    }
    for (name, file) in [("minecraft:overworld", "overworld"), ("minecraft:nether", "nether")] {
        if let Ok(text) = ::std::fs::read_to_string(dir.join(format!("biome_parameters/{file}.json"))) {
            world.registry(gather::PRESETS).put_text(name, text);
        }
    }
    let enabled = ::horizon_mod_package::enabled::EnabledMods::read(root).ok();
    let conditions = enabled.as_ref().map(|mods| ::horizon_world::conditions::LoadConditions::new(mods.server_ids()));
    if let Some(mods) = &enabled {
        world.mods = mods.server_ids().map(|id| id.to_string()).collect();
    }
    let allowed = |path: &str, text: &str| {
        let Some(conditions) = conditions.as_ref().filter(|_| text.contains("conditions")) else { return true };
        ::serde_json::from_str(text).map_or(true, |value| conditions.allows_file(&value, path))
    };
    // The game's tags of kinds it doesn't prepare, then the mods' files.
    let own = ResourceSource::directory(root.to_owned());
    let mods = lock(&MODS).clone();
    for (source, folders) in [(Some(own), &OWN[..]), (mods, &FOLDERS[..])] {
        let Some(source) = source else { continue };
        for path in source.list_under("data", folders) {
            let wanted = match gather::file(&path) {
                Some(File::Entry(..)) => true,
                Some(File::Tag(kind, _)) => tag_wanted(&kind),
                None => false,
            };
            if wanted
                && let Ok(text) = source.read_to_string(&path)
                && allowed(&path, &text)
            {
                world.add_mod_file(&path, text);
            }
        }
    }
    for (_, name) in KINDS {
        for (id, text) in overrides.entries(name) {
            world.registry(name).put_text(id, text.to_owned());
        }
    }
    for (_, name) in gather::TAGS {
        let tags = overrides.tags(name).map(|(id, _, text)| (id.to_owned(), text.to_owned()));
        for (id, text) in tags.collect::<Vec<_>>() {
            world.add_prepared(name, BTreeMap::from([(id, text)]));
        }
    }
    for (name, text) in overrides.entries(FILES) {
        let Some((_, path)) = name.split_once(' ') else { continue };
        if allowed(path, text) {
            world.add_pack_file(path, text.to_owned());
        }
    }
    world.format = i32::try_from(::horizon_core::version::DATA_PACK_FORMAT.0).unwrap_or(i32::MAX);
    world.breaks_parity = ::mod_lithostitched::settings::now().breaks_seed_parity;
    world.seed = overrides.entries(FACTS).find(|(id, _)| *id == "seed").and_then(|(_, seed)| seed.parse().ok());
    world
}

/// The dimension types and timelines this mod changed in the world that opened last: collection, id and JSON. The game
/// reads them before it makes any land, so they aren't in its generator's files.
static SKIES: Mutex<Vec<(String, String, String)>> = Mutex::new(Vec::new());

/// A world is about to open, and this is what its data packs change.
pub fn skies(resources: &Path, overrides: impl FnOnce() -> WorldgenOverrides) {
    lock(&SKIES).clear();
    if !::mod_lithostitched::settings::on() {
        return;
    }
    let asked = |text: &str| engine::SKIES.iter().any(|kind| text.contains(kind));
    let overrides = overrides();
    let of_mods = || {
        let mods = lock(&MODS).clone();
        mods.is_some_and(|mods| {
            let files = mods.list_under("data", &[engine::MODIFIERS]);
            files.iter().any(|file| mods.read_to_string(file).is_ok_and(|text| asked(&text)))
        })
    };
    if overrides.entries(FILES).any(|(_, text)| asked(text)) || of_mods() || ::mod_lithostitched::api::has_modifiers() {
        *lock(&SKIES) = engine::skies(gathered(&resources.join("worldgen"), &overrides));
    }
}

/// The dimension types with this mod's changes, for the shapes and rules of the levels.
pub fn with_dimension_types(overrides: &mut WorldgenOverrides) {
    for (kind, id, text) in lock(&SKIES).iter().filter(|(kind, ..)| kind == "dimension_types") {
        overrides.set(kind, id, text.clone());
    }
}

/// Asks the game for something it reads from the files of a world, with this mod's changes among them. `None` where the
/// game's own goes on: when there are none, or when we asked it ourselves.
pub fn with_skies<T>(packs: &PackOverlay<'_>, ask: impl FnOnce(&PackOverlay<'_>) -> T) -> Option<T> {
    ::std::thread_local! {
        static ASKING: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    let skies = lock(&SKIES).clone();
    if skies.is_empty() || ASKING.get() {
        return None;
    }
    let mut files = packs.files.to_vec();
    for (kind, id, text) in skies {
        let name = format!("{}/{id}", if kind == "timelines" { "timeline" } else { "dimension_type" });
        let text = vec![text.into_bytes()];
        match files.binary_search_by(|(other, _)| other.cmp(&name)) {
            Ok(at) => files[at].1 = text,
            Err(at) => files.insert(at, (name, text)),
        }
    }
    ASKING.set(true);
    let answer = ask(&PackOverlay { files: &files, ..*packs });
    ASKING.set(false);
    Some(answer)
}

/// The world's dimensions: its own, or those of a usual new world.
fn stems(dir: &Path, overrides: &WorldgenOverrides) -> BTreeMap<String, Value> {
    let mut stems = BTreeMap::new();
    let usual = bundle(dir, "world_presets").remove("minecraft:normal");
    let usual = usual.and_then(|text| ::mod_lithostitched::serde_json::from_str::<Value>(&text).ok()).unwrap_or_default();
    for (id, stem) in usual["dimensions"].as_object().into_iter().flatten() {
        stems.insert(id.clone(), stem.clone());
    }
    for (id, text) in overrides.entries("dimensions").chain(overrides.entries(STEMS)) {
        if let Ok(stem) = ::mod_lithostitched::serde_json::from_str(text) {
            stems.insert(id.to_owned(), stem);
        }
    }
    stems
}

/// What kind of creature each creature is.
fn categories(root: &Path) -> BTreeMap<String, String> {
    let bytes = ::std::fs::read(root.join("entity-types.json")).unwrap_or_default();
    let types: BTreeMap<String, Value> = ::mod_lithostitched::serde_json::from_slice(&bytes).unwrap_or_default();
    let category = |value: &Value| value["category"].as_str().map(str::to_owned);
    types.iter().filter_map(|(id, value)| Some((id.clone(), category(value)?))).collect()
}

/// The world with this mod's changes: what the game reads instead of `overrides`, and the rest of what we know of it.
pub fn changed(
    dir: &Path,
    overrides: &WorldgenOverrides,
    registry: &'static BlockRegistry,
) -> Result<(WorldgenOverrides, Arc<Live>), String> {
    let mut worlds = lock(&WORLDS);
    let same = |entry: &Entry| {
        entry.dir == dir && entry.asked == *overrides && ::std::ptr::eq(entry.live.registry, registry)
    };
    if let Some(entry) = worlds.iter().find(|entry| same(entry)) {
        return Ok((entry.ours.clone(), entry.live.clone()));
    }
    let mut world = gathered(dir, overrides);
    let mut hash = DefaultHasher::new();
    (dir, overrides, ::std::ptr::from_ref(registry) as usize, world.breaks_parity).hash(&mut hash);
    world.key = format!("{:016x}", hash.finish());
    for state in 0..registry.len() as u32 {
        let Some(state) = registry.state(::horizon_world::registry::BlockStateId(state)) else { continue };
        if !state.properties.is_empty() && !world.properties.contains_key(&state.name) {
            let names = state.properties.iter().map(|(name, _)| name.to_string()).collect();
            world.properties.insert(state.name.clone(), names);
        }
    }
    let stems = stems(dir, overrides);
    let root = dir.parent().unwrap_or(dir);
    let maker = Arc::new(Maker::new(dir, registry, &mut world)?);
    let made = engine::make(world, &stems, &categories(root), &*maker, &Points, super::fnr_litho_sampling::biomes_of);
    for note in &made.notes {
        ::log::warn!("Lithostitched: {note}");
    }
    let mut ours = overrides.clone();
    for (kind, id, text) in &made.changes {
        ours.set(kind, id, text.clone());
    }
    for (id, stem) in made.stems.iter().filter(|(id, stem)| stems.get(*id) != Some(*stem)) {
        ours.set("dimensions", id, stem.to_string());
    }
    for (id, dimension) in &made.dimensions {
        ours.set("dimensions", id, dimension.stem.to_string());
    }
    if made.world.breaks_parity {
        super::fnr_litho_ships::add(dir, &mut ours);
    }
    if let Some(providers) = made.world.registries.get("state_providers") {
        maker.set_providers(&providers.texts());
    }
    let functions = Functions::new(&made);
    let data = Mutex::default();
    let structures = !overrides.entries(FACTS).any(|(id, value)| id == "structures" && value == "false");
    let stems = made.stems.clone();
    let structures_kept = super::fnr_litho_structures::Kept::new(&made);
    let live = Arc::new(Live { made, registry, maker, functions, data, stems, structures, structures_kept });
    if worlds.len() >= MOST {
        worlds.remove(0);
    }
    worlds.push(Entry { dir: dir.to_owned(), asked: overrides.clone(), ours: ours.clone(), live: live.clone() });
    Ok((ours, live))
}

::std::thread_local! {
    static INSIDE: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
}

/// What the game keeps of the worlds it made ready.
type Kept = Mutex<Vec<(PathBuf, WorldgenOverrides, Arc<GeneratorData>)>>;
/// How `world_data.rs` asks for `data`. It has the same words there.
type Answers = fn(
    &Path,
    &WorldgenOverrides,
    &'static BlockRegistry,
    &Kept,
) -> Option<::horizon_client::Result<Arc<GeneratorData>>>;

/// `shared_data_with` with this mod's changes. `None` where the game's own goes on: when we asked it ourselves.
pub fn data(
    dir: &Path,
    overrides: &WorldgenOverrides,
    registry: &'static BlockRegistry,
    kept_by_game: &Kept,
) -> Option<::horizon_client::Result<Arc<GeneratorData>>> {
    if INSIDE.get() || !::mod_lithostitched::settings::on() {
        return None;
    }
    let (ours, live) = match changed(dir, overrides, registry) {
        Ok(changed) => changed,
        Err(error) => {
            ::log::error!("Lithostitched can't change this world: {error}");
            return None;
        }
    };
    // One at a time. What was made for this world before has the changes to biomes in it.
    let mut kept = lock(&live.data);
    if let Some(data) = kept.upgrade() {
        return Some(Ok(data));
    }
    // The other mods' changes to biomes come first.
    INSIDE.set(true);
    let first = ::horizon_client::vanillagen::shared_data_with(dir, &ours, registry);
    INSIDE.set(false);
    let first = match first {
        Ok(first) => first,
        Err(error) => return Some(Err(error)),
    };
    if live.made.biomes.is_empty() {
        *kept = Arc::downgrade(&first);
        return Some(Ok(first));
    }
    let mut again = ours;
    for (number, name) in first.biome_names().iter().enumerate() {
        let text = first.biome_json(::horizon_world::worldgen::biome::BiomeId(number as u32));
        if let Some(text) = biome(&live, name, text) {
            again.set("biomes", name, text);
        }
    }
    let data = match GeneratorData::load_with(dir, registry, &again) {
        Ok(data) => data,
        Err(error) => return Some(Err(error.into())),
    };
    for warning in data.warnings() {
        ::log::warn!("Horizon: data pack worldgen: {warning}");
    }
    let mut cache = lock(kept_by_game);
    // In the place of the one that lacks our changes.
    cache.retain(|(.., other)| !Arc::ptr_eq(other, &first));
    cache.push((dir.to_owned(), again, data.clone()));
    *kept = Arc::downgrade(&data);
    Some(Ok(data))
}

type Table = Arc<::horizon_client::biome::Biomes>;

/// The game's list of biomes for a world with these data packs, with this mod's changes in it. `None` where the game's own
/// goes on: when there are none, or when we asked it ourselves.
pub fn known_biomes(resources: &Path, base: &Table, packs: &[&::horizon_client::datapack::DataPack]) -> Option<Table> {
    /// The last answer: a world asks this more than once while it opens.
    static LAST: Mutex<Option<(PathBuf, WorldgenOverrides, Arc<Vec<Change>>)>> = Mutex::new(None);
    if INSIDE.get() || !::mod_lithostitched::settings::on() {
        return None;
    }
    let dir = resources.join("worldgen");
    let (mut overrides, _) = ::horizon_client::datapack::worldgen_overrides(packs, |_| true);
    add_packs(&mut overrides, packs, None);
    let mut last = lock(&LAST);
    let same = |(folder, asked, _): &&(PathBuf, WorldgenOverrides, _)| *folder == dir && *asked == overrides;
    let changes = match last.as_ref().filter(same) {
        Some((.., changes)) => changes.clone(),
        None => {
            let changes = Arc::new(engine::biomes(gathered(&dir, &overrides), &categories(resources)));
            *last = Some((dir, overrides, changes.clone()));
            changes
        }
    };
    drop(last);
    ::mod_lithostitched::atmosphere::set_times(None);
    let timed = |file: Option<&::serde_json::Value>| file.and_then(|file| file.get(TIMELINES)).map(|names| names.to_string());
    let (written, _) = ::horizon_client::datapack::worldgen_overrides(packs, |_| true);
    let written = written.entries("biomes").any(|(_, text)| text.contains(TIMELINES))
        || base.list.iter().any(|biome| timed(base.pack_file(&biome.name)).is_some());
    if changes.is_empty() && !written {
        return None;
    }
    // The other mods' changes come first.
    INSIDE.set(true);
    let table = crate::game::world_loading::biomes_for_packs(resources, base, packs);
    INSIDE.set(false);
    let mut files: Vec<(String, ::serde_json::Value)> = Vec::new();
    for name in table.list.iter().map(|biome| &biome.name) {
        let own = table.builtin_file(name);
        let now = table.pack_file(name).cloned();
        let changed = changes.iter().any(|change| change.biomes.contains(name));
        if !changed && now == own {
            continue;
        }
        let Some(now) = now.or(own.filter(|_| changed)) else { continue };
        let new = changed.then(|| with_changes(&changes, name, &now.to_string())).flatten();
        let new = new.and_then(|text| ::serde_json::from_str(&text).ok());
        files.push((name.clone(), new.unwrap_or(now)));
    }
    let read = |text: String| ::mod_lithostitched::serde_json::from_str::<Value>(&text).ok();
    let times: BTreeMap<String, Value> =
        files.iter().filter_map(|(name, file)| Some((name.clone(), timed(Some(file)).and_then(read)?))).collect();
    if !times.is_empty() {
        let (mut overrides, _) = ::horizon_client::datapack::worldgen_overrides(packs, |_| true);
        add_packs(&mut overrides, packs, None);
        let times = engine::biome_times(gathered(&resources.join("worldgen"), &overrides), &times);
        ::mod_lithostitched::atmosphere::set_times(Some(&times));
    }
    Some(Arc::new(table.with_packs(files.iter().map(|(name, file)| (name.as_str(), file)))))
}

/// The biome with this mod's changes, if it has any.
pub fn biome(live: &Live, name: &str, text: &str) -> Option<String> {
    with_changes(&live.made.biomes, name, text)
}

fn with_changes(changes: &[Change], name: &str, text: &str) -> Option<String> {
    if !changes.iter().any(|change| change.biomes.contains(name)) {
        return None;
    }
    let mut value: Value = ::mod_lithostitched::serde_json::from_str(text).ok()?;
    ::mod_lithostitched::biomes::apply(changes, name, &mut value);
    Some(value.to_string())
}
