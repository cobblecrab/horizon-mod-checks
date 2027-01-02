// Structures that are put together from pieces, laid out by this mod (`jigsaw.rs` in the crate): `fnr_litho_structures`.
//
// The game gives a mod's structures pieces of their own, which can't have features in them and don't lead the ground from
// one to the next. So a second generator lays them out, and the real one gets them the way it gets structures from a saved
// chunk: as the game's own pieces.
use ::horizon_client::save::SaveDir;
use ::horizon_client::vanillagen::VanillaTerrain;
use ::horizon_core::bounding_box::BoundingBox;
use ::horizon_core::nbt::{Compound, JavaString, Tag};
use ::horizon_core::position::ChunkPos;
use ::horizon_core::random::{LegacyRandom, RandomSource, WorldgenRandom};
use ::horizon_world::registry::BlockRegistry;
use ::horizon_world::worldgen::generator::{GeneratorWorker, OverworldGenerator, SavedStructureStarts};
use ::horizon_world::worldgen::height_provider::HeightProvider;
use ::horizon_world::worldgen::live::LiveFeatures;
use ::horizon_world::worldgen::structure::StructureResources;
use ::horizon_world::worldgen::structure::legacy::{LegacyPiece, PieceContext, piece_tag};
use ::horizon_world::worldgen::structure::mod_types::{ModStructureType, ModStructureTypes};
use ::horizon_world::worldgen::structure::start::{Piece as TheirPiece, StartContext, StructureStart};
use ::mod_lithostitched::jigsaw::{self, Config, Jigsaw, Piece, Pools, Site, Template, Templates, Tools, Turn};
use ::mod_lithostitched::json::full;
use ::mod_lithostitched::land::{At, Dice, Plan, Side, Top};
use ::mod_lithostitched::placement::Condition;
use ::mod_lithostitched::serde_json::Value;
use ::mod_lithostitched::structures::{CONDITIONS, JIGSAW, OTHER};
use ::std::cell::RefCell;
use ::std::collections::{HashMap, HashSet};
use ::std::sync::{Arc, Mutex, OnceLock, Weak};

use super::fnr_litho_engine::{self as engine, Live, lock};
use super::fnr_litho_ground::heights;
use super::fnr_litho_pieces::Drawing;
use super::fnr_litho_others::{Other, Standing};
use super::fnr_litho_sampling::Planner;

type Outcome<T> = ::core::result::Result<T, String>;

fn warn(text: String) {
    ::log::warn!("Lithostitched: {text}");
}

// ------------------------------------------------------------------------------------------- what a world keeps ready

/// A structure that is ready to be laid out.
struct Ready {
    config: Config,
    height: HeightProvider,
    conditions: Vec<Condition>,
}

/// What a world keeps for its structures.
#[derive(Default)]
pub struct Kept {
    pools: Pools,
    ready: Mutex<HashMap<String, Option<Arc<Ready>>>>,
    templates: Mutex<HashMap<String, Arc<Template>>>,
    /// Whether any structure is laid out here.
    any: bool,
    /// The game's own structures whose blocks change on their way.
    changing: HashSet<String>,
    drawings: Mutex<HashMap<String, Arc<Drawing>>>,
    /// What there's to pick from, by list.
    lists: Mutex<HashMap<String, Option<Arc<Vec<String>>>>>,
    others: Mutex<HashMap<String, Option<Arc<Other>>>>,
    resources: OnceLock<Option<Arc<StructureResources>>>,
    /// By dimension: how to get the structures of a chunk that was saved.
    saves: Mutex<HashMap<String, Arc<SavedStructureStarts>>>,
}

impl Kept {
    pub fn new(made: &::mod_lithostitched::engine::Made) -> Self {
        let texts = |kind: &str| made.world.registries.get(kind).map(|all| all.texts()).unwrap_or_default();
        let ours = [JIGSAW, OTHER].map(|kind| format!("\"{kind}\""));
        let structures = texts("structures");
        let any = structures.values().any(|text| ours.iter().any(|kind| text.contains(kind)));
        let changing = structures.into_iter().filter(|(_, text)| text.contains("\"changes\":true")).map(|(id, _)| id);
        Self { changing: changing.collect(), pools: Pools::new(texts("template_pools")), any, ..Self::default() }
    }

    /// The files of buildings.
    pub fn resources(&self, live: &Live) -> Option<Arc<StructureResources>> {
        let read = || {
            let features = LiveFeatures::new(&lock(&live.data).upgrade()?);
            features.map_err(|error| warn(format!("the buildings: {error}"))).ok()??.structure_resources()
        };
        self.resources.get_or_init(read).clone()
    }

    /// A building's file, ready for the block changers.
    pub fn drawing(&self, resources: &StructureResources, name: &str) -> Option<Arc<Drawing>> {
        if let Some(drawing) = lock(&self.drawings).get(name) {
            return Some(drawing.clone());
        }
        let drawing = Arc::new(Drawing::new(resources.template(name)?));
        Some(lock(&self.drawings).entry(name.to_owned()).or_insert(drawing).clone())
    }

    /// The buildings in one of this mod's lists.
    pub fn templates_of(&self, live: &Live, name: &str) -> Option<Arc<Vec<String>>> {
        let read = || {
            let list = live.made.world.registries.get("lithostitched/template_list").and_then(|all| all.read_only(name));
            let names: Vec<String> = list?.as_array()?.iter().filter_map(|one| one.as_str().map(full)).collect();
            (!names.is_empty()).then(|| Arc::new(names))
        };
        lock(&self.lists).entry(name.to_owned()).or_insert_with(|| {
            let list = read();
            if list.is_none() {
                warn(format!("no list of buildings {name}"));
            }
            list
        }).clone()
    }

    pub fn other(&self, live: &Live, id: &str) -> Option<Arc<Other>> {
        if let Some(other) = lock(&self.others).get(id) {
            return other.clone();
        }
        let other = Other::read(live, id).map_err(|error| warn(format!("structure {id}: {error}"))).ok().map(Arc::new);
        lock(&self.others).entry(id.to_owned()).or_insert(other).clone()
    }

    fn ready(&self, live: &Live, id: &str) -> Option<Arc<Ready>> {
        if let Some(ready) = lock(&self.ready).get(id) {
            return ready.clone();
        }
        let read = || -> Outcome<Ready> {
            let text = live.made.world.registries.get("structures").and_then(|all| all.texts().remove(id));
            let value: Value =
                ::mod_lithostitched::serde_json::from_str(&text.ok_or("not there")?).map_err(|error| error.to_string())?;
            let maker = &*live.maker;
            let conditions = value[CONDITIONS].as_array().into_iter().flatten().map(|one| Condition::read(maker, one));
            Ok(Ready {
                config: Config::read(maker, &value, value["vanilla"] == true, live.made.world.breaks_parity)?,
                height: HeightProvider::from_json(&value["start_height"].to_string()).map_err(|error| format!("{error:?}"))?,
                conditions: conditions.collect::<Outcome<_>>()?,
            })
        };
        let ready = read().map_err(|error| warn(format!("structure {id}: {error}"))).ok().map(Arc::new);
        lock(&self.ready).entry(id.to_owned()).or_insert(ready).clone()
    }
}

fn side(direction: &str) -> Side {
    Side::ALL.into_iter().find(|side| side.name() == direction).unwrap_or(Side::North)
}

struct Buildings<'a> {
    live: &'a Live,
    resources: &'a StructureResources,
}

impl Templates for Buildings<'_> {
    fn template(&self, name: &str) -> Arc<Template> {
        let known = &self.live.structures_kept.templates;
        if let Some(template) = lock(known).get(name) {
            return template.clone();
        }
        let theirs = self.resources.lazy_template(name);
        let jigsaws = (0..theirs.palettes().len()).map(|palette| {
            let all = theirs.jigsaws(palette, &|state| self.resources.jigsaw_horizontal(state));
            all.iter()
                .map(|one| {
                    let state = self.resources.registry.state(one.state);
                    let way = state.and_then(|state| state.properties.get("orientation").map(|way| way.as_str()));
                    let (front, top) = way.and_then(|way| way.split_once('_')).unwrap_or(("north", "up"));
                    Jigsaw {
                        at: one.pos,
                        front: side(front),
                        top: side(top),
                        rollable: one.rollable,
                        name: one.name.as_str().into(),
                        pool: one.pool.as_str().into(),
                        target: one.target.as_str().into(),
                        placement_priority: one.placement_priority,
                        selection_priority: one.selection_priority,
                    }
                })
                .collect()
        });
        let template = Arc::new(Template::new(theirs.size(::horizon_world::worldgen::structure::Rotation::None), jigsaws.collect()));
        lock(known).entry(name.to_owned()).or_insert(template).clone()
    }
}

// ----------------------------------------------------------------------------------------- the place it's laid out in

struct Drawn<'a>(&'a mut WorldgenRandom<LegacyRandom>);

impl Dice for Drawn<'_> {
    fn below(&mut self, bound: i32) -> i32 {
        self.0.next_int_bound(bound).unwrap_or(0)
    }
    fn float(&mut self) -> f32 {
        self.0.next_float()
    }
    fn double(&mut self) -> f64 {
        self.0.next_double()
    }
    fn long(&mut self) -> i64 {
        self.0.next_long()
    }
    fn int(&mut self) -> i32 {
        self.0.next_int()
    }
    fn boolean(&mut self) -> bool {
        self.0.next_boolean()
    }
    fn gaussian(&mut self) -> f64 {
        self.0.next_gaussian()
    }
}

pub struct Here<'a> {
    pub context: &'a mut dyn StartContext,
    pub live: &'a Live,
    pub dimension: &'a str,
}

impl Plan for Here<'_> {
    fn biome(&mut self, at: At) -> String {
        let biome = self.context.noise_biome(at.map(|part| part >> 2));
        let data = lock(&self.live.data).upgrade();
        data.and_then(|data| data.biome_names().get(biome.0 as usize).map(|name| name.to_string())).unwrap_or_default()
    }
    fn first_free(&mut self, top: Top, x: i32, z: i32) -> i32 {
        self.context.base_height(x, z, heights(top))
    }
    fn noisy(&self) -> bool {
        self.live.functions.noisy(self.dimension)
    }
    fn density(&mut self, density: &Value, at: At) -> Option<f64> {
        self.live.functions.value(self.dimension, self.context.seed(), density, at)
    }
    fn router(&mut self, target: &str, at: At) -> Option<f64> {
        let part = self.live.functions.router(self.dimension, target)?;
        self.density(part, at)
    }
}

impl Site for Here<'_> {
    fn bottom(&self) -> i32 {
        self.context.min_y()
    }
    fn top(&self) -> i32 {
        self.context.max_y()
    }
    fn solid(&mut self, x: i32, z: i32) -> Vec<bool> {
        let column = self.context.noise_column(x, z);
        (self.context.min_y()..=self.context.max_y()).map(|y| column.get(y).is_solid()).collect()
    }
    fn plan(&mut self) -> &mut dyn Plan {
        self
    }
}

// --------------------------------------------------------------------------------------------- this mod's structures

::std::thread_local! {
    /// The dimension this thread is laying structures out for. Everywhere else this mod's structures say that there's
    /// none, so that the game goes on to the next one of its set, as it would then.
    static LAYING: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The dimension and chunk this thread's generator asked the saved structures of. It makes the chunk's others next.
    static ASKED: RefCell<(String, [i32; 2])> = const { RefCell::new((String::new(), [0; 2])) };
    /// The world whose structure was laid out last.
    static LAID_IN: RefCell<Weak<Live>> = const { RefCell::new(Weak::new()) };
    /// A structure that a command laid out, on its way to pieces that can be put down.
    static PLACED: RefCell<Option<(ChunkPos, Compound)>> = const { RefCell::new(None) };
    /// The second generators' workers that aren't at work.
    static WORKERS: RefCell<Vec<(Arc<OverworldGenerator>, GeneratorWorker)>> = const { RefCell::new(Vec::new()) };
}

/// The dimension that this thread's generator makes a chunk's structures for.
pub fn dimension(chunk: ChunkPos) -> String {
    let asked = || ASKED.with_borrow(|(name, at)| (*at == [chunk.x, chunk.z]).then(|| name.clone()));
    LAYING.with_borrow(Clone::clone).or_else(asked).unwrap_or_else(|| "minecraft:overworld".into())
}

struct Laying;

impl ModStructureType for Laying {
    fn prepare_config(&self, config: &::serde_json::Value) -> Outcome<Arc<Tag>> {
        let text = |key: &str| Tag::String(config[key].as_str().unwrap_or_default().into());
        Ok(Arc::new(Tag::compound([("world", text("world")), ("id", text("id"))])))
    }
    fn find_generation_point(
        &self,
        context: &mut dyn StartContext,
        resources: &StructureResources,
        chunk: ChunkPos,
        config: &Arc<Tag>,
        random: &mut WorldgenRandom<LegacyRandom>,
    ) -> Option<(At, Vec<Box<dyn LegacyPiece>>)> {
        let dimension = LAYING.with_borrow(Clone::clone)?;
        let text = |key: &str| match config.get(key) {
            Some(Tag::String(text)) => text.to_string_lossy().to_string(),
            _ => String::new(),
        };
        let live = engine::world(&text("world"))?;
        LAID_IN.set(Arc::downgrade(&live));
        let ready = live.structures_kept.ready(&live, &text("id"))?;
        let height = ready.height.sample(random, context.generation()).ok()?;
        let seed = context.seed();
        let templates = Buildings { live: &live, resources };
        let ours = |list: &Value| ::mod_lithostitched::processors::is_ours(&live.made.world, list);
        let tools = Tools { maker: &*live.maker, templates: &templates, ours: &ours, warn };
        let pools = &live.structures_kept.pools;
        let mut here = Here { context, live: &live, dimension: &dimension };
        let at = [chunk.x * 16, height, chunk.z * 16];
        let begun = jigsaw::begin(&ready.config, pools, tools, &mut here, seed, at, &mut Drawn(random))?;
        let at = begun.at;
        if !here.context.column_has_valid_biome(at[0], at[2], at[1], at[1])
            || !ready.conditions.iter().all(|condition| condition.test(&mut here, at))
        {
            return None;
        }
        let pieces = jigsaw::go_on(&ready.config, pools, tools, &mut here, begun, &mut Drawn(random));
        let laid = |piece: &Piece| Box::new(Laid::new(piece, ready.config.waterlogging)) as Box<dyn LegacyPiece>;
        Some((at, pieces.iter().map(laid).collect()))
    }
    fn load_piece(&self, _: &BlockRegistry, _: &Compound) -> Option<Box<dyn LegacyPiece>> {
        None
    }
}

/// A piece on its way to the real generator, as the game would have saved it.
#[derive(Debug)]
struct Laid {
    area: BoundingBox,
    tag: Compound,
}

const LAID: &str = "lithostitched:laid";

pub fn tag(value: &Value) -> Tag {
    match value {
        Value::Bool(yes) => Tag::Byte(i8::from(*yes)),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => i32::try_from(whole).map_or(Tag::Long(whole), Tag::Int),
            None => Tag::Double(number.as_f64().unwrap_or(0.0).to_bits()),
        },
        Value::String(text) => Tag::String(text.as_str().into()),
        Value::Array(list) => Tag::List(list.iter().map(tag).collect()),
        Value::Object(fields) => {
            Tag::Compound(fields.iter().map(|(key, value)| (JavaString::from(key.as_str()), tag(value))).collect())
        }
        Value::Null => Tag::End,
    }
}

impl Laid {
    fn new(piece: &Piece, waterlogging: bool) -> Self {
        let area = BoundingBox::new(piece.area.low, piece.area.high);
        let mut all = piece_tag("minecraft:jigsaw", area, None, 0);
        let way = |rigid: bool| Tag::String(if rigid { "rigid" } else { "terrain_matching" }.into());
        let junctions = piece.junctions.iter().map(|one| {
            Tag::compound([
                ("source_x", Tag::Int(one.x)),
                ("source_ground_y", Tag::Int(one.ground)),
                ("source_z", Tag::Int(one.z)),
                ("delta_y", Tag::Int(one.drop)),
                ("dest_proj", way(one.rigid)),
            ])
        });
        let turn = match piece.turn {
            Turn::None => "NONE",
            Turn::Clockwise90 => "CLOCKWISE_90",
            Turn::Clockwise180 => "CLOCKWISE_180",
            Turn::Counterclockwise90 => "COUNTERCLOCKWISE_90",
        };
        for (key, value) in [
            ("PosX", Tag::Int(piece.at[0])),
            ("PosY", Tag::Int(piece.at[1])),
            ("PosZ", Tag::Int(piece.at[2])),
            ("ground_level_delta", Tag::Int(piece.ground)),
            ("pool_element", tag(&piece.element.saved)),
            ("rotation", Tag::String(turn.into())),
            ("junctions", Tag::List(junctions.collect())),
        ] {
            all.insert(key.into(), value);
        }
        if !waterlogging {
            all.insert("liquid_settings".into(), Tag::String("ignore_waterlogging".into()));
        }
        Self { area, tag: all }
    }
}

impl LegacyPiece for Laid {
    fn bounding_box(&self) -> BoundingBox {
        self.area
    }
    fn type_name(&self) -> &'static str {
        LAID
    }
    fn save(&self) -> Option<Compound> {
        Some(self.tag.clone())
    }
    fn post_process(&self, _: &mut PieceContext<'_>) -> ::horizon_world::worldgen::structure::legacy::Result<()> {
        Ok(())
    }
}

pub fn types(types: &mut ModStructureTypes) {
    types.insert(JIGSAW.into(), Arc::new(Laying));
    types.insert(OTHER.into(), Arc::new(Standing));
}

// -------------------------------------------------------------------------------------------- to the real generator

/// A worker of a second generator, for as long as `act` takes.
pub fn with_worker<T>(generator: &Arc<OverworldGenerator>, act: impl FnOnce(&mut GeneratorWorker) -> T) -> T {
    let waiting = WORKERS.with_borrow_mut(|workers| {
        let place = workers.iter().position(|(other, _)| Arc::ptr_eq(other, generator))?;
        Some(workers.swap_remove(place).1)
    });
    let mut worker = waiting.unwrap_or_else(|| generator.worker());
    let answer = act(&mut worker);
    WORKERS.with_borrow_mut(|workers| {
        // The others hold on to worlds that may be closed.
        workers.retain(|(other, _)| Arc::strong_count(other) > 1);
        workers.push((generator.clone(), worker));
    });
    answer
}

/// The structures of this mod that start in a chunk, as they would have been saved.
fn laid(live: &Arc<Live>, dimension: &str, seed: i64, chunk: ChunkPos) -> Option<Compound> {
    if !live.structures_kept.any || !live.structures {
        return None;
    }
    let generator = Planner::new(live.clone(), dimension.to_owned(), seed).layouts()?;
    let before = LAYING.replace(Some(dimension.to_owned()));
    let starts = with_worker(&generator, |worker| worker.structure_starts(chunk));
    LAYING.set(before);
    let ours = starts.iter().filter(|start| {
        matches!(start.pieces.first(), Some(TheirPiece::Legacy(piece)) if piece.type_name() == LAID)
    });
    Some(ours.filter_map(|start| Some((JavaString::from(start.name.as_str()), start.save()?))).collect())
}

/// A structure as the world has it saved, and with `read` also as the game reads it. Only for the real generator.
pub fn again(live: &Arc<Live>, dimension: &str, chunk: ChunkPos, id: &str, read: bool) -> Option<(Tag, Option<Arc<StructureStart>>)> {
    if LAYING.with_borrow(Option::is_some) {
        return None;
    }
    let saved = lock(&live.structures_kept.saves).get(dimension).cloned()?;
    let start = saved(chunk)?.remove(&JavaString::from(id))?;
    if !read {
        return Some((start, None));
    }
    // The second generator reads what is saved as it is.
    let generator = Planner::new(live.clone(), dimension.to_owned(), live.made.world.seed.unwrap_or(0)).layouts()?;
    let before = LAYING.replace(Some(dimension.to_owned()));
    let starts = with_worker(&generator, |worker| worker.structure_starts(chunk));
    LAYING.set(before);
    let found = starts.iter().find(|start| start.name == id && matches!(start.pieces.first(), Some(TheirPiece::Legacy(_))));
    Some((start, found.cloned()))
}

/// A structure for a command, which `make` asks the game for.
pub fn for_command(
    dimension: &str,
    chunk: ChunkPos,
    make: impl FnOnce() -> Option<Arc<StructureStart>>,
) -> Option<Arc<StructureStart>> {
    let before = LAYING.replace(Some(dimension.to_owned()));
    let start = make().and_then(|start| {
        if !matches!(start.pieces.first(), Some(TheirPiece::Legacy(piece)) if piece.type_name() == LAID) {
            return Some(start);
        }
        let live = LAID_IN.with_borrow(Weak::upgrade)?;
        let generator = Planner::new(live.clone(), dimension.to_owned(), live.made.world.seed.unwrap_or(0)).new_one(true)?;
        generator.set_saved_starts(plain(&live, dimension));
        let saved = Compound::from_iter([(JavaString::from(start.name.as_str()), start.save()?)]);
        PLACED.set(Some((chunk, saved)));
        let starts = generator.worker().structure_starts(chunk);
        PLACED.set(None);
        starts.iter().find(|other| other.name == start.name).cloned()
    });
    LAYING.set(before);
    start
}

/// The game puts down a pool's building by itself now, for a command or a jigsaw block.
pub fn jigsaw_comes(game: &crate::game::Game, pool: &str, target: &str, max_depth: i32, position: At, keep_jigsaws: bool) {
    let Some(terrain) = game.end.locator() else { return };
    let query = ::horizon_world::worldgen::generator::JigsawQuery { pool, target, max_depth, position };
    if let Some(all) = terrain.jigsaw_pieces(&query) {
        super::fnr_litho_pieces::pieces_come(&all.pieces, position, keep_jigsaws);
    }
}

/// What a second generator gets from a saved world: everything, as it is.
pub fn plain(live: &Arc<Live>, dimension: &str) -> Arc<SavedStructureStarts> {
    let (weak, dimension) = (Arc::downgrade(live), dimension.to_owned());
    Arc::new(move |chunk| {
        if let Some(placed) = PLACED.with_borrow(|placed| placed.as_ref().filter(|(at, _)| *at == chunk).map(|(_, start)| start.clone())) {
            return Some(placed);
        }
        let saved = lock(&weak.upgrade()?.structures_kept.saves).get(&dimension).cloned();
        saved.and_then(|saved| saved(chunk))
    })
}

/// Where a generator of this dimension gets the structures that it doesn't make itself.
pub fn source(live: &Arc<Live>, dimension: &str, seed: i64) -> Arc<SavedStructureStarts> {
    let (weak, dimension) = (Arc::downgrade(live), dimension.to_owned());
    Arc::new(move |chunk| {
        let live = weak.upgrade()?;
        let saved = lock(&live.structures_kept.saves).get(&dimension).cloned();
        let mut saved = saved.and_then(|saved| saved(chunk));
        // Those come from this mod again, which looks up what is saved (`again`).
        if let Some(saved) = &mut saved {
            saved.retain(|name, _| !live.structures_kept.changing.contains(&*name.to_string_lossy()));
        }
        let starts = saved.or_else(|| laid(&live, &dimension, seed, chunk));
        ASKED.set((dimension.clone(), [chunk.x, chunk.z]));
        starts
    })
}

/// A world's generator is ready, and hasn't made anything.
pub fn made(terrain: &VanillaTerrain, dimension: &str, save: &Arc<SaveDir>) {
    use ::horizon_client::streaming::ChunkGenerator;
    let Some(live) = engine::of(terrain.generator_data()) else { return };
    let save = Arc::downgrade(save);
    let saved = move |chunk: ChunkPos| match save.upgrade()?.raw_chunk(chunk.x, chunk.z)?.tag.get("structures")?.get("starts")? {
        Tag::Compound(starts) => Some(starts.clone()),
        _ => None,
    };
    lock(&live.structures_kept.saves).insert(dimension.to_owned(), Arc::new(saved));
    let seed = live.made.world.seed.unwrap_or(0);
    let asked = live.clone();
    ::mod_lithostitched::atmosphere::open(::mod_lithostitched::atmosphere::Open {
        dimensions: ::mod_lithostitched::atmosphere::in_order(live.stems.keys()),
        structures: live.made.attributes.clone(),
        region: Box::new(move |dimension, place| super::fnr_litho_sampling::region_line(&asked, dimension, place)),
    });
    // The first one stays: the game offers its own later.
    terrain.set_saved_starts(source(&live, dimension, seed));
}
