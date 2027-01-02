// Density functions that ask each other, which biome goes where, and what the generator would make in places that aren't
// made yet: `fnr_litho_sampling`.
use ::horizon_core::bounding_box::BoundingBox;
use ::horizon_core::density::graph::DensityCompiler;
use ::horizon_core::density::{DensitySampler, SamplerContext};
use ::horizon_core::noise::DensityVolume;
use ::horizon_core::position::ChunkPos;
use ::horizon_world::registry::BlockStateId;
use ::horizon_world::worldgen::climate::quantize;
use ::horizon_world::worldgen::density::DensityRegistry;
use ::horizon_world::worldgen::generator::{GeneratorWorker, OverworldGenerator};
use ::horizon_world::worldgen::mod_biome_sources::{ModBiomeMapper, ModBiomeMapperType, mod_biome_sources};
use ::horizon_world::worldgen::mod_density_functions::{ModDensityFunction, ModDensityFunctionType};
use ::mod_lithostitched::density::router_part;
use ::mod_lithostitched::engine::Made;
use ::mod_lithostitched::injectors::{Climate, Spot};
use ::mod_lithostitched::json::full;
use ::mod_lithostitched::land::{At, Plan, Top};
use ::mod_lithostitched::leaf::Leaf;
use ::mod_lithostitched::placement::ROUTER;
use ::mod_lithostitched::serde_json::Value;
use ::std::cell::{Cell, RefCell};
use ::std::collections::{BTreeMap, BTreeSet, HashMap};
use ::std::rc::Rc;
use ::std::sync::{Arc, Mutex};

use super::fnr_litho_engine::{self as engine, Live, lock};
use super::fnr_litho_heights::{Flat, Heights, Land};

type Outcome<T> = ::core::result::Result<T, String>;

fn failed(error: impl ::core::fmt::Debug) -> String {
    format!("{error:?}")
}

/// A density function that is ready to be asked.
#[derive(Clone)]
pub struct Asked {
    sampler: Arc<dyn DensitySampler>,
    /// Whether height doesn't matter.
    flat: bool,
}

impl Asked {
    fn at(&self, place: At) -> f64 {
        with_context(|context| self.sampler.sample_value(context, place)).map_or(0.0, f64::from)
    }
}

::std::thread_local! {
    static CONTEXT: Cell<Option<SamplerContext>> = const { Cell::new(None) };
}

/// Room to work in, used again. A function that asks another one meanwhile gets its own.
fn with_context<T>(act: impl FnOnce(&mut SamplerContext) -> T) -> T {
    let mut context = CONTEXT.take().unwrap_or_default();
    let result = act(&mut context);
    CONTEXT.set(Some(context));
    result
}

/// What the noise router and the rest of a dimension's settings say.
struct Settings {
    legacy: bool,
    /// The parts of the noise router, by the names the original has for them.
    router: BTreeMap<&'static str, Value>,
    sea_level: i32,
    all: Value,
}

/// The world's noises and density functions, and those that are ready to be asked.
pub struct Functions {
    noises: BTreeMap<String, String>,
    densities: BTreeMap<String, Value>,
    settings: BTreeMap<String, Settings>,
    /// By seed, the old way of random numbers or not, and what was asked.
    ready: Mutex<HashMap<(i64, bool, String), Asked>>,
    structures: BTreeMap<String, String>,
    lands: Mutex<HashMap<(String, i64), Option<Arc<Land>>>>,
    flats: Mutex<HashMap<String, Option<Arc<Flat>>>>,
}

impl Functions {
    pub fn new(made: &Made) -> Self {
        let texts = |kind: &str| made.world.registries.get(kind).map(|all| all.texts()).unwrap_or_default();
        let read = |text: &String| ::mod_lithostitched::serde_json::from_str::<Value>(text).unwrap_or_default();
        let all = texts("settings");
        let settings = made.settings.iter().filter_map(|(dimension, id)| {
            let value = read(all.get(id)?);
            let settings = Settings {
                legacy: value["legacy_random_source"].as_bool() == Some(true),
                router: ROUTER.iter().filter_map(|part| Some((*part, router_part(&value, part)?))).collect(),
                sea_level: value["sea_level"].as_i64().unwrap_or(63) as i32,
                all: value,
            };
            Some((dimension.clone(), settings))
        });
        let settings = settings.collect();
        let densities = texts("densities").iter().map(|(id, text)| (id.clone(), read(text))).collect();
        let (noises, structures) = (texts("noises"), texts("structures"));
        Self { noises, densities, settings, ready: Mutex::default(), structures, lands: Mutex::default(), flats: Mutex::default() }
    }

    /// The ground of a dimension, to ask how high it is.
    fn land(&self, live: &Live, dimension: &str, seed: i64, level: (i32, i32)) -> Option<Arc<Land>> {
        let mut lands = lock(&self.lands);
        let made = lands.entry((dimension.to_owned(), seed)).or_insert_with(|| {
            let settings = &self.settings.get(dimension)?.all;
            let (mut noises, mut densities) = (BTreeMap::new(), BTreeMap::new());
            self.needed(&settings["noise_router"]["final_density"], &mut noises, &mut densities);
            self.needed(&settings["aquifers"], &mut noises, &mut densities);
            match Land::new(settings, (&noises, &densities), &self.structures, live.registry, level, seed) {
                Ok(land) => Some(Arc::new(land)),
                Err(error) => {
                    ::log::warn!("Lithostitched: the ground of {dimension}: {error}");
                    None
                }
            }
        });
        made.clone()
    }

    /// Whether the land of a dimension is made of noise.
    pub fn noisy(&self, dimension: &str) -> bool {
        self.settings.contains_key(dimension)
    }

    /// The layers of a dimension that is flat.
    fn flat(&self, live: &Live, dimension: &str, level: (i32, i32)) -> Option<Arc<Flat>> {
        let mut flats = lock(&self.flats);
        let read = || {
            let states = lock(&live.data).upgrade()?.block_states().clone();
            Some(Arc::new(Flat::read(live.stems.get(dimension)?, live.registry, states, level)?))
        };
        flats.entry(dimension.to_owned()).or_insert_with(read).clone()
    }

    fn legacy(&self, dimension: &str) -> bool {
        self.settings.get(dimension).is_some_and(|settings| settings.legacy)
    }

    /// The noises and density functions that `value` names, also in what it names.
    fn needed(&self, value: &Value, noises: &mut BTreeMap<String, String>, densities: &mut BTreeMap<String, String>) {
        match value {
            Value::String(name) => {
                let name = full(name);
                if let Some(noise) = self.noises.get(&name) {
                    noises.insert(name.clone(), noise.clone());
                }
                if let Some(inside) = self.densities.get(&name)
                    && densities.insert(name, inside.to_string()).is_none()
                {
                    self.needed(inside, noises, densities);
                }
            }
            Value::Object(fields) => fields.values().for_each(|inside| self.needed(inside, noises, densities)),
            Value::Array(list) => list.iter().for_each(|inside| self.needed(inside, noises, densities)),
            _ => {}
        }
    }

    /// What a density function says at a place in a dimension.
    pub fn value(&self, dimension: &str, seed: i64, value: &Value, at: At) -> Option<f64> {
        let ready = self.ready(value, seed, self.legacy(dimension));
        Some(ready.map_err(|error| ::log::warn!("Lithostitched: a density function: {error}")).ok()?.at(at))
    }

    /// A part of a dimension's noise router.
    pub fn router(&self, dimension: &str, part: &str) -> Option<&Value> {
        self.settings.get(dimension)?.router.get(part)
    }

    pub fn ready(&self, value: &Value, seed: i64, legacy: bool) -> Outcome<Asked> {
        let key = (seed, legacy, value.to_string());
        if let Some(asked) = lock(&self.ready).get(&key) {
            return Ok(asked.clone());
        }
        let (mut noises, mut densities) = (BTreeMap::new(), BTreeMap::new());
        self.needed(value, &mut noises, &mut densities);
        let mut registry = DensityRegistry::from_json(&noises, &densities).map_err(failed)?;
        let function = registry.decode_functions(&[&key.2]).map_err(failed)?[0];
        let mut compiler = DensityCompiler::new_seeded(registry.into_graph(), seed, legacy);
        let flat = compiler.graph().domain_axes(function).is_ok_and(|axes| axes & 2 == 0);
        let asked = Asked { sampler: compiler.get_sampler(function).map_err(failed)?, flat };
        lock(&self.ready).insert(key, asked.clone());
        Ok(asked)
    }
}

// ------------------------------------------------------------------------------------------------ density functions

pub struct Density {
    pub name: &'static str,
}

impl ModDensityFunctionType for Density {
    fn owner(&self) -> &str {
        "lithostitched"
    }
    fn decode(&self, json: &str) -> Outcome<Arc<dyn ModDensityFunction>> {
        let value: Value = ::mod_lithostitched::serde_json::from_str(json).map_err(|error| error.to_string())?;
        if self.name == "internal/slope" {
            let dimension = value["dimension"].as_str().unwrap_or_default().to_owned();
            return Ok(Arc::new(Slope { live: engine::key_of(&value), dimension }));
        }
        // The game reads every density function there is before this mod wrote ours in its words. Those are never asked.
        Ok(match Leaf::read(&value) {
            Ok(leaf) => Arc::new(Ours { leaf, live: engine::key_of(&value), inputs: Mutex::default() }),
            Err(_) => Arc::new(Nothing),
        })
    }
}

/// Holds the place of a function that is never asked.
struct Nothing;

impl ModDensityFunction for Nothing {
    fn range(&self) -> [f32; 2] {
        [-1e6, 1e6]
    }
    fn varies_with_y(&self) -> bool {
        true
    }
    fn sample(&self, _: At, _: i64) -> f32 {
        0.0
    }
    fn fill(&self, _: At, _: At, _: [usize; 3], _: i64, out: &mut [f32]) {
        out.fill(0.0);
    }
}

struct Ours {
    leaf: Leaf,
    live: Option<Arc<Live>>,
    /// The functions it asks, by seed.
    inputs: Mutex<Vec<(i64, Arc<[Asked]>)>>,
}

impl Ours {
    fn inputs(&self, seed: i64) -> Arc<[Asked]> {
        if self.leaf.inputs.is_empty() {
            return Arc::new([]);
        }
        let mut known = lock(&self.inputs);
        if let Some((_, inputs)) = known.iter().find(|(other, _)| *other == seed) {
            return inputs.clone();
        }
        let ready = |value: &Value| self.live.as_ref()?.functions.ready(value, seed, self.leaf.legacy).ok();
        let all: Option<Arc<[Asked]>> = self.leaf.inputs.iter().map(ready).collect();
        let inputs = all.unwrap_or_else(|| {
            if self.live.is_some() {
                ::log::warn!("Lithostitched: a density function names something that isn't there: {:?}", self.leaf.inputs);
            }
            Arc::new([])
        });
        known.push((seed, inputs.clone()));
        inputs
    }
}

impl ModDensityFunction for Ours {
    fn range(&self) -> [f32; 2] {
        self.leaf.range()
    }
    fn varies_with_y(&self) -> bool {
        self.leaf.varies_with_y()
    }
    fn sample(&self, place: At, seed: i64) -> f32 {
        let inputs = self.inputs(seed);
        self.leaf.at(seed, place, &mut |number, there| inputs.get(number).map_or(0.0, |input| input.at(there)))
    }
    fn fill(&self, origin: At, step: At, [sx, sy, sz]: [usize; 3], seed: i64, out: &mut [f32]) {
        let inputs = self.inputs(seed);
        let sizes = [sx as i32, sy as i32, sz as i32];
        // What's asked at the places themselves is worked out for all of them at once, as soon as it's asked.
        let mut whole: Vec<Option<Vec<f32>>> = vec![None; inputs.len()];
        let high = if self.leaf.varies_with_y() { sy } else { 1 };
        for z in 0..sz {
            for x in 0..sx {
                let row = (z * sx + x) * sy;
                for y in 0..high {
                    let place = [
                        origin[0].wrapping_add(step[0].wrapping_mul(x as i32)),
                        origin[1].wrapping_add(step[1].wrapping_mul(y as i32)),
                        origin[2].wrapping_add(step[2].wrapping_mul(z as i32)),
                    ];
                    out[row + y] = self.leaf.at(seed, place, &mut |number, there| {
                        let Some(input) = inputs.get(number) else { return 0.0 };
                        if !self.leaf.asks_here(number) {
                            return input.at(there);
                        }
                        let values = whole[number].get_or_insert_with(|| volume(input, origin, step, sizes));
                        f64::from(values[(x * sz + z) * sy + y])
                    });
                }
                let value = out[row];
                out[row + high..row + sy].fill(value);
            }
        }
    }
}

/// All values of a box, x after x, then z after z.
fn volume(input: &Asked, origin: At, step: At, sizes: At) -> Vec<f32> {
    let mut values = vec![0.0; sizes.iter().map(|size| *size as usize).product()];
    let answer = DensityVolume::new(sizes, origin, step).map_err(failed).and_then(|volume| {
        with_context(|context| {
            let answer = input.sampler.sample_volume(context, &mut values, volume).map_err(failed);
            // What was kept belongs to this box.
            context.reset();
            answer
        })
    });
    if answer.is_ok() {
        return values;
    }
    let mut number = 0;
    for x in 0..sizes[0] {
        for z in 0..sizes[2] {
            for y in 0..sizes[1] {
                values[number] = input.at([origin[0] + step[0] * x, origin[1] + step[1] * y, origin[2] + step[2] * z]) as f32;
                number += 1;
            }
        }
    }
    values
}

/// How much higher the highest of the four columns around a place is than the lowest, as far as they are in its chunk.
struct Slope {
    live: Option<Arc<Live>>,
    dimension: String,
}

/// The ground in the chunks that were asked last: of which world, dimension and seed, whether it makes way for structures,
/// and the chunk.
type Grounds = Vec<(String, String, i64, bool, [i32; 2], Rc<Heights>)>;

::std::thread_local! {
    static GROUND: RefCell<Grounds> = const { RefCell::new(Vec::new()) };
}

impl Planner {
    /// How high the ground of a chunk is. The land itself has made way for structures, a place that's only asked about
    /// hasn't.
    fn heights(&mut self, chunk: [i32; 2], with_structures: bool) -> Option<Rc<Heights>> {
        let live = self.live.clone();
        let key = &live.made.world.key;
        let known = GROUND.with_borrow(|ground| {
            let same = |(world, dimension, seed, structures, place, _): &&(String, String, i64, bool, [i32; 2], Rc<Heights>)| {
                *place == chunk
                    && *structures == with_structures
                    && *seed == self.seed
                    && *dimension == self.dimension
                    && world == key
            };
            ground.iter().rev().find(same).map(|(.., heights)| heights.clone())
        });
        if known.is_some() {
            return known;
        }
        let (dimension, seed) = (self.dimension.clone(), self.seed);
        let heights = self.ask(|asker| {
            let land = live.functions.land(&live, &dimension, seed, asker.generator.level())?;
            let around = with_structures.then(|| {
                let starts = asker.worker.structure_references(ChunkPos { x: chunk[0], z: chunk[1] });
                land.around(&starts, chunk)
            });
            let heights = land.heights(chunk, around.flatten());
            heights.map_err(|error| ::log::warn!("Lithostitched: the ground of {dimension}: {error}")).ok()
        })??;
        let heights: Rc<Heights> = heights.into();
        GROUND.with_borrow_mut(|ground| {
            if ground.len() >= 32 {
                ground.remove(0);
            }
            ground.push((key.clone(), dimension, seed, with_structures, chunk, heights.clone()));
        });
        Some(heights)
    }

    /// The bare land at a place that the game doesn't show: `Heights::bare`.
    pub fn bare(&mut self, at: At) -> BlockStateId {
        if let Some(flat) = self.flat() {
            return flat.state(at[1]);
        }
        let name = self.heights([at[0] >> 4, at[2] >> 4], true).map_or("minecraft:air", |heights| heights.bare(at));
        self.live.registry.default_state(name).unwrap_or(BlockStateId(0))
    }

    fn flat(&mut self) -> Option<Arc<Flat>> {
        let live = self.live.clone();
        if live.functions.noisy(&self.dimension) {
            return None;
        }
        let level = self.ask(|asker| asker.generator.level())?;
        live.functions.flat(&live, &self.dimension, level)
    }
}

impl ModDensityFunction for Slope {
    fn range(&self) -> [f32; 2] {
        [0.0, 8192.0]
    }
    fn varies_with_y(&self) -> bool {
        false
    }
    fn sample(&self, [x, _, z]: At, seed: i64) -> f32 {
        // The land that is asked how high it is has the same rule in it.
        if BUSY.get() {
            return 0.0;
        }
        let Some(live) = &self.live else { return 0.0 };
        let heights = Planner::new(live.clone(), self.dimension.clone(), seed).heights([x >> 4, z >> 4], true);
        let height = heights.map(|heights| {
            let at = |x: i32, z: i32| heights.surface[(z * 16 + x) as usize];
            let (x, z) = (x & 15, z & 15);
            let around = [at(x, (z - 1).max(0)), at(x, (z + 1).min(15)), at((x - 1).max(0), z), at((x + 1).min(15), z)];
            around.iter().max().unwrap_or(&0) - around.iter().min().unwrap_or(&0)
        });
        height.unwrap_or(0) as f32
    }
    fn fill(&self, origin: At, step: At, [sx, sy, sz]: [usize; 3], seed: i64, out: &mut [f32]) {
        for z in 0..sz {
            for x in 0..sx {
                let place = [origin[0] + step[0] * x as i32, 0, origin[2] + step[2] * z as i32];
                let row = (z * sx + x) * sy;
                out[row..row + sy].fill(self.sample(place, seed));
            }
        }
    }
}

// ----------------------------------------------------------------------------------------------------------- biomes

pub struct Injectors;

impl ModBiomeMapperType for Injectors {
    fn decode(&self, config: &str) -> Outcome<Arc<dyn ModBiomeMapper>> {
        let value: Value = ::mod_lithostitched::serde_json::from_str(config).map_err(|error| error.to_string())?;
        let dimension = value["dimension"].as_str().unwrap_or_default().to_owned();
        let live = engine::key_of(&value).filter(|live| live.made.dimensions.contains_key(&dimension));
        Ok(Arc::new(Biomes { live, dimension, ready: Mutex::default() }))
    }
}

struct Biomes {
    live: Option<Arc<Live>>,
    dimension: String,
    ready: Mutex<Vec<(i64, Arc<Ready>)>>,
}

/// The six numbers of the climate and the density functions the injectors ask, for one seed.
struct Ready {
    number: u64,
    climate: Vec<Asked>,
    densities: Vec<Asked>,
}

const CLIMATE: [&str; 6] = ["temperature", "vegetation", "continents", "erosion", "depth", "ridges"];

impl Biomes {
    fn ready(&self, live: &Live, seed: i64) -> Outcome<Arc<Ready>> {
        let mut known = lock(&self.ready);
        if let Some((_, ready)) = known.iter().find(|(other, _)| *other == seed) {
            return Ok(ready.clone());
        }
        let functions = &live.functions;
        let settings = functions.settings.get(&self.dimension).ok_or("no noise settings")?;
        let climate = CLIMATE.iter().map(|part| {
            let function = settings.router.get(part).ok_or_else(|| format!("no {part}"))?;
            functions.ready(function, seed, settings.legacy)
        });
        let injected = &live.made.dimensions[&self.dimension].injected;
        let densities = injected.densities.iter().map(|value| functions.ready(value, seed, settings.legacy));
        static NUMBER: ::std::sync::atomic::AtomicU64 = ::std::sync::atomic::AtomicU64::new(1);
        let ready = Arc::new(Ready {
            number: NUMBER.fetch_add(1, ::std::sync::atomic::Ordering::Relaxed),
            climate: climate.collect::<Outcome<_>>()?,
            densities: densities.collect::<Outcome<_>>()?,
        });
        known.push((seed, ready.clone()));
        Ok(ready)
    }
}

/// The numbers of the column that was asked last, for the functions to which height doesn't matter.
#[derive(Default)]
struct Column {
    number: u64,
    place: [i32; 2],
    values: Vec<Option<f64>>,
}

::std::thread_local! {
    static COLUMN: Cell<Column> = const { Cell::new(Column { number: 0, place: [0; 2], values: Vec::new() }) };
}

struct Here<'a> {
    ready: &'a Ready,
    /// Where the climate is asked, and where the density functions are.
    place: At,
    exact: At,
    climate: Option<Climate>,
    column: Column,
}

impl Here<'_> {
    fn ask(&mut self, number: usize) -> f64 {
        let (asked, place) = match number.checked_sub(CLIMATE.len()) {
            Some(number) => (&self.ready.densities[number], self.exact),
            None => (&self.ready.climate[number], self.place),
        };
        if !asked.flat {
            return asked.at(place);
        }
        *self.column.values[number].get_or_insert_with(|| asked.at(place))
    }
}

impl Spot for Here<'_> {
    fn climate(&mut self) -> Climate {
        if let Some(climate) = self.climate {
            return climate;
        }
        let climate = ::core::array::from_fn(|part| quantize(self.ask(part) as f32));
        self.climate = Some(climate);
        climate
    }
    fn density(&mut self, number: usize) -> f64 {
        self.ask(CLIMATE.len() + number)
    }
}

impl ModBiomeMapper for Biomes {
    fn additional_biomes(&self) -> Vec<String> {
        let Some(live) = &self.live else { return Vec::new() };
        let injected = &live.made.dimensions[&self.dimension].injected;
        injected.names[..injected.possible].to_vec()
    }
    fn map(&self, parent: &str, quart: At, seed: i64) -> Outcome<Option<u16>> {
        let Some(live) = &self.live else { return Ok(None) };
        let ready = self.ready(live, seed)?;
        let place = quart.map(|part| part << 2);
        if let Some(Err(exact)) = LINE.take() {
            let values = vec![None; CLIMATE.len() + ready.densities.len()];
            let column = Column { values, ..Column::default() };
            let mut here = Here { ready: &ready, place, exact, climate: None, column };
            LINE.set(Some(Ok(live.made.dimensions[&self.dimension].injected.region_line(parent, &mut here))));
            return Ok(None);
        }
        let mut column = COLUMN.take();
        if column.number != ready.number || column.place != [place[0], place[2]] {
            column.number = ready.number;
            column.place = [place[0], place[2]];
            column.values.clear();
            column.values.resize(CLIMATE.len() + ready.densities.len(), None);
        }
        let mut here = Here { ready: &ready, place, exact: place, climate: None, column };
        let biome = live.made.dimensions[&self.dimension].injected.biome(parent, &mut here);
        COLUMN.set(here.column);
        Ok(biome)
    }
}

/// The line about regions on the F3 screen. `None` where biomes don't go through this mod.
pub fn region_line(live: &Arc<Live>, dimension: &str, place: At) -> Option<String> {
    live.made.dimensions.get(dimension)?;
    let mut planner = Planner::new(live.clone(), dimension.to_owned(), live.made.world.seed?);
    LINE.set(Some(Err(place)));
    // The biome that the game itself would put there is only known on the way.
    planner.biome(place);
    LINE.take()?.ok()
}

::std::thread_local! {
    /// The block that `region_line` asks about, then the line.
    static LINE: Cell<Option<Result<String, At>>> = const { Cell::new(None) };
}

/// The biomes that a source without points can have.
pub fn biomes_of(source: &Value) -> Vec<String> {
    let kind = full(source["type"].as_str().unwrap_or_default());
    if kind == "minecraft:the_end" {
        return ["the_end", "end_highlands", "end_midlands", "small_end_islands", "end_barrens"].map(full).to_vec();
    }
    mod_biome_sources().get(&kind).map(|source| source.possible_biomes().to_vec()).unwrap_or_default()
}

// ------------------------------------------------------------------------------------- what the generator would make

/// A generator beside the real one, only to ask things.
/// The second of the two only lays out this mod's structures, for the real one and for the first.
type Generators = Vec<(String, String, i64, [Arc<OverworldGenerator>; 2])>;
static GENERATORS: Mutex<Generators> = Mutex::new(Vec::new());

struct Asker {
    world: String,
    dimension: String,
    seed: i64,
    generator: Arc<OverworldGenerator>,
    worker: GeneratorWorker,
    /// What conditions asked before. The address finds it quickly; the value says that it's still the same one.
    functions: HashMap<usize, (Value, Option<Asked>)>,
}

::std::thread_local! {
    static ASKERS: RefCell<Vec<Rc<RefCell<Asker>>>> = const { RefCell::new(Vec::new()) };
    /// Whether this thread is asking a generator right now.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

pub struct Planner {
    live: Arc<Live>,
    pub dimension: String,
    seed: i64,
    asker: Option<Option<Rc<RefCell<Asker>>>>,
}

impl Planner {
    pub fn new(live: Arc<Live>, dimension: String, seed: i64) -> Self {
        Self { live, dimension, seed, asker: None }
    }

    pub fn sea_level(&self) -> i32 {
        self.live.functions.settings.get(&self.dimension).map_or(63, |settings| settings.sea_level)
    }

    /// The biome of one block, with the game's rough edges between biomes.
    pub fn biome_at(&mut self, [x, y, z]: At) -> String {
        let zoom = ::horizon_core::biome::BiomeZoom::new(::horizon_core::biome::obfuscate_seed(self.seed));
        let quart = zoom.quart_at_block(::horizon_core::position::BlockPos::new(x, y, z));
        self.biome(quart.map(|part| part << 2))
    }

    fn generator(&self) -> Option<Arc<OverworldGenerator>> {
        Some(self.generators()?[0].clone())
    }

    /// The generator that lays out this mod's structures.
    pub fn layouts(&self) -> Option<Arc<OverworldGenerator>> {
        Some(self.generators()?[1].clone())
    }

    fn generators(&self) -> Option<[Arc<OverworldGenerator>; 2]> {
        let mut all = lock(&GENERATORS);
        let key = &self.live.made.world.key;
        let same = |(world, dimension, seed, _): &&(String, String, i64, [Arc<OverworldGenerator>; 2])| {
            world == key && *dimension == self.dimension && *seed == self.seed
        };
        if let Some((.., generators)) = all.iter().find(same) {
            return Some(generators.clone());
        }
        let generator = self.new_one(self.live.structures)?;
        let generators = [generator.clone(), Arc::new(generator.sibling())];
        generator.set_saved_starts(super::fnr_litho_structures::source(&self.live, &self.dimension, self.seed));
        generators[1].set_saved_starts(super::fnr_litho_structures::plain(&self.live, &self.dimension));
        // Those of other worlds are done.
        all.retain(|(world, ..)| world == key);
        all.push((key.clone(), self.dimension.clone(), self.seed, generators.clone()));
        Some(generators)
    }

    /// A generator that knows nothing of the world yet, for one structure of a command: the others keep what they saw.
    pub fn new_one(&self, structures: bool) -> Option<Arc<OverworldGenerator>> {
        let data = lock(&self.live.data).upgrade()?;
        // In the game's own words: it was built with a JSON reader of its own.
        let stem = self.live.stems.get(&self.dimension);
        let stem: Option<::serde_json::Value> = stem.and_then(|stem| ::serde_json::from_str(&stem.to_string()).ok());
        let made = OverworldGenerator::for_world_with_settings(
            data,
            self.seed,
            "minecraft:normal",
            &self.dimension,
            structures,
            stem.as_ref(),
            None,
        );
        match made {
            Ok(generator) => Some(Arc::new(generator)),
            Err(error) => {
                ::log::warn!("Lithostitched: can't ask what {} would be like: {error}", self.dimension);
                None
            }
        }
    }

    fn asker(&mut self) -> Option<Rc<RefCell<Asker>>> {
        if let Some(asker) = &self.asker {
            return asker.clone();
        }
        let key = &self.live.made.world.key;
        let known = ASKERS.with_borrow(|askers| {
            let same = |asker: &&Rc<RefCell<Asker>>| {
                let asker = asker.borrow();
                asker.world == *key && asker.dimension == self.dimension && asker.seed == self.seed
            };
            askers.iter().find(same).cloned()
        });
        let asker = known.or_else(|| {
            let generator = self.generator()?;
            let asker = Rc::new(RefCell::new(Asker {
                world: key.clone(),
                dimension: self.dimension.clone(),
                seed: self.seed,
                worker: generator.worker(),
                generator,
                functions: HashMap::new(),
            }));
            ASKERS.with_borrow_mut(|askers| {
                askers.retain(|asker| asker.borrow().world == *key);
                askers.push(asker.clone());
            });
            Some(asker)
        });
        self.asker = Some(asker.clone());
        asker
    }

    fn ask<T>(&mut self, act: impl FnOnce(&mut Asker) -> T) -> Option<T> {
        let asker = self.asker()?;
        let mut asker = asker.try_borrow_mut().ok()?;
        let before = BUSY.replace(true);
        let answer = act(&mut asker);
        BUSY.set(before);
        Some(answer)
    }

    fn function(&mut self, value: &Value, place: At) -> Option<f64> {
        let live = self.live.clone();
        let legacy = live.functions.legacy(&self.dimension);
        let asked = self.ask(|asker| {
            let known = asker.functions.entry(::std::ptr::from_ref(value) as usize).or_default();
            if known.0 != *value {
                let ready = live.functions.ready(value, asker.seed, legacy);
                let ready = ready.map_err(|error| ::log::warn!("Lithostitched: a density function: {error}")).ok();
                *known = (value.clone(), ready);
            }
            known.1.clone()
        })??;
        Some(asked.at(place))
    }

    /// The structures that reach into a chunk.
    pub fn structures(&mut self, chunk: ChunkPos) -> Vec<Arc<::horizon_world::worldgen::structure::start::StructureStart>> {
        self.ask(|asker| asker.worker.structure_references(chunk)).unwrap_or_default()
    }

    /// Whether a structure has a piece in this box.
    pub fn structure_in(&mut self, structure: Option<&str>, low: At, high: At) -> bool {
        let wanted = BoundingBox::new(low, high);
        let found = self.ask(|asker| {
            for x in low[0] >> 4..=high[0] >> 4 {
                for z in low[2] >> 4..=high[2] >> 4 {
                    for start in asker.worker.structure_references(ChunkPos { x, z }) {
                        let named = structure.is_none_or(|name| start.name == name);
                        if named && start.pieces.iter().any(|piece| piece.bounding_box().intersects(&wanted)) {
                            return true;
                        }
                    }
                }
            }
            false
        });
        found.unwrap_or(false)
    }
}

impl Plan for Planner {
    fn biome(&mut self, at: At) -> String {
        let quart = at.map(|part| part >> 2);
        self.ask(|asker| asker.worker.noise_biomes(&[quart]).pop().flatten()).flatten().unwrap_or_default()
    }
    fn first_free(&mut self, top: Top, x: i32, z: i32) -> i32 {
        if let Some(flat) = self.flat() {
            return flat.first_free(super::fnr_litho_ground::heights(top));
        }
        let Some(heights) = self.heights([x >> 4, z >> 4], false) else { return 0 };
        let column = ((z & 15) * 16 + (x & 15)) as usize;
        match top {
            Top::OceanFloorWg | Top::OceanFloor => heights.floor[column],
            _ => heights.surface[column],
        }
    }
    fn noisy(&self) -> bool {
        self.live.functions.noisy(&self.dimension)
    }
    fn density(&mut self, density: &Value, at: At) -> Option<f64> {
        self.function(density, at)
    }
    fn router(&mut self, target: &str, at: At) -> Option<f64> {
        let live = self.live.clone();
        self.function(live.functions.settings.get(&self.dimension)?.router.get(target)?, at)
    }
}
