// The game's blocks, its land while it's being made, and its own providers and predicates, as this mod's pieces want
// them: `fnr_litho_ground`.
use ::horizon_core::geometry::Direction;
use ::horizon_core::position::{BlockPos, ChunkPos};
use ::horizon_core::random::{InvalidBound, PositionalRandom, RandomSource};
use ::horizon_world::block_collision::{BlockCollisionRegistry, DynamicCollisionWorld, ShulkerCollisionState};
use ::horizon_world::block_support::{BlockSupportRegistry, SupportType};
use ::horizon_world::block_survival::{BlockSurvivalRegistry, SurvivalDefinitions, SurvivalRule, SurvivalWorld};
use ::horizon_world::collision::CachedCollisionRegistry;
use ::horizon_world::dynamic_support::DynamicSupportWorld;
use ::horizon_world::fluid::FluidState;
use ::horizon_world::block_properties::{BlockPropertiesRegistry, BlockProperty, BoundBlockProperty};
use ::horizon_world::heightmap::HeightmapType;
use ::horizon_world::registry::{BlockStateJsonCodec, BlockRegistry, BlockStateId, BlockTableFile};
use ::horizon_world::worldgen::anchor::WorldGenerationContext;
use ::horizon_world::worldgen::biome::BiomeId;
use ::horizon_world::worldgen::biome_predicate::BiomePredicateBindings;
use ::horizon_world::worldgen::block_predicate::BlockPredicate;
use ::horizon_world::worldgen::climate::TargetPoint;
use ::horizon_world::worldgen::climate::{ClimateIndex, Parameter, ParameterPoint};
use ::horizon_world::block_placement::BlockPlacementBindings;
use ::horizon_world::worldgen::block_feature::FeatureBlockBindings;
use ::horizon_world::worldgen::feature::FeatureWorld;
use ::horizon_world::worldgen::material_condition::MaterialConditionRegistry;
use ::horizon_world::worldgen::feature_graph::FeatureDefinition;
use ::horizon_world::worldgen::mod_features::{ModFeatureRandom, ModFeatureWorld};
use ::horizon_world::worldgen::mod_placement_modifiers::ModPlacementWorld;
use ::horizon_world::worldgen::placement::{PlacementContext, PlacementQueryError};
use ::horizon_world::worldgen::state_provider::{BlockStateProvider, StateProviderBindings, StateProviderCatalog};
use ::horizon_world::worldgen::structure::legacy::PieceRandom;
use ::horizon_world::worldgen::value_provider::{FloatProvider, IntProvider};
use ::mod_lithostitched::asked::{Answers, AnswersTags, Asked, Told};
use ::mod_lithostitched::injectors::{Climate, Lists, Nearest, Point};
use ::mod_lithostitched::json::{Read, full};
use ::mod_lithostitched::land::{At, Blocks, Dice, Floats, Ints, Land, Plan, Predicate, Provider, Side, Top};
use ::mod_lithostitched::placement::Ground;
use ::mod_lithostitched::world::World;
use ::mod_lithostitched::serde_json::{Value, json};
use ::std::borrow::Cow;
use ::std::cell::RefCell;
use ::std::collections::{BTreeMap, BTreeSet, HashMap};
use ::std::path::{Path, PathBuf};
use ::std::sync::{Arc, Mutex, OnceLock, RwLock};

use super::fnr_litho_sampling::Planner;
use super::fnr_litho_tree_blocks::TreeBlocks;

// ---------------------------------------------------------------------------------------------------------- blocks

/// The blocks and their tags.
pub struct Table {
    pub registry: &'static BlockRegistry,
    air: Vec<bool>,
    /// A bit for every state.
    tags: HashMap<String, Box<[u64]>>,
    solid: OnceLock<[BoundBlockProperty; 2]>,
    /// What a block becomes with the properties of a state.
    alike: RwLock<HashMap<(u32, u32), u32>>,
    dir: PathBuf,
}

type Properties = (CachedCollisionRegistry<'static>, BlockPropertiesRegistry<'static>);

const AIR: [&str; 3] = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"];

impl Table {
    fn new(dir: &Path, registry: &'static BlockRegistry, tags: &BTreeMap<String, Vec<String>>) -> Self {
        let mut air = Vec::with_capacity(registry.len());
        let mut states: HashMap<&str, Vec<usize>> = HashMap::new();
        for number in 0..registry.len() {
            let name = registry.state(BlockStateId(number as u32)).map_or("", |state| state.name.as_str());
            // A mod's block can be made like air.
            air.push(AIR.contains(&registry.template(name)));
            states.entry(name).or_default().push(number);
        }
        let bits = |names: &Vec<String>| {
            let mut bits = vec![0; registry.len().div_ceil(64)].into_boxed_slice();
            for state in names.iter().filter_map(|name| states.get(name.as_str())).flatten() {
                bits[state / 64] |= 1 << (state % 64);
            }
            bits
        };
        let tags = tags.iter().map(|(tag, names)| (tag.clone(), bits(names))).collect();
        Self { registry, air, tags, solid: OnceLock::new(), alike: RwLock::default(), dir: dir.to_owned() }
    }

    fn properties(&self) -> ::std::io::Result<Properties> {
        let collisions = BlockTableFile::open(&self.dir.join("blocks/cached-collision.nbt"), self.registry)?;
        let collisions = CachedCollisionRegistry::from_table(collisions.table("collision")?)?;
        let file = BlockTableFile::open(&self.dir.join("blocks/block-properties.nbt"), self.registry)?;
        let properties = BlockPropertiesRegistry::from_table(file.table("block property")?, &collisions)?;
        Ok((collisions, properties))
    }

    /// The same. Reading it takes a while, so it's kept.
    fn known(&self) -> Read<Arc<Properties>> {
        type Known = (PathBuf, &'static BlockRegistry, Arc<Properties>);
        static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
        let mut known = super::fnr_litho_engine::lock(&KNOWN);
        if let Some((dir, registry, properties)) = &*known
            && *dir == self.dir
            && ::std::ptr::eq(*registry, self.registry)
        {
            return Ok(properties.clone());
        }
        let properties = Arc::new(self.properties().map_err(failed)?);
        *known = Some((self.dir.clone(), self.registry, properties.clone()));
        Ok(properties)
    }

    /// Every state of these blocks.
    pub fn states(&self, names: &[String]) -> BTreeSet<BlockStateId> {
        let all = (0..self.registry.len() as u32).map(BlockStateId);
        all.filter(|state| names.iter().any(|name| name == self.name(state.0))).collect()
    }

    fn solids(&self) -> &[BoundBlockProperty; 2] {
        self.solid.get_or_init(|| {
            let (_, properties) = &*self.known().expect("the game's own list of what blocks are like");
            [properties.bind(BlockProperty::Solid), properties.bind(BlockProperty::SolidRender)]
        })
    }
}

impl Blocks for Table {
    fn name(&self, state: u32) -> &str {
        self.registry.state(BlockStateId(state)).map_or("minecraft:air", |state| state.name.as_str())
    }
    fn property(&self, state: u32, name: &str) -> Option<&str> {
        self.registry.state(BlockStateId(state))?.properties.get(name).map(|value| value.as_str())
    }
    fn properties(&self, state: u32) -> Vec<(String, String)> {
        let state = self.registry.state(BlockStateId(state));
        state.map(|state| state.properties.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()).unwrap_or_default()
    }
    fn usual(&self, block: &str) -> u32 {
        let air = || self.registry.default_state("minecraft:air");
        self.registry.default_state(block).or_else(air).map_or(0, |state| state.0)
    }
    fn with(&self, state: u32, property: &str, value: &str) -> u32 {
        let Some(old) = self.registry.state(BlockStateId(state)) else { return state };
        if !old.properties.contains_key(property) {
            return state;
        }
        let mut new = old.clone();
        new.properties.insert(property.into(), value.into());
        self.registry.id(&new).map_or(state, |state| state.0)
    }
    fn values(&self, block: &str, property: &str) -> Vec<String> {
        self.registry.property_values(block, property).into_iter().map(str::to_owned).collect()
    }
    fn like(&self, block: &str, state: u32) -> u32 {
        let (from, usual) = (self.name(state), self.usual(block));
        if from == block {
            return state;
        }
        if let Some(known) = self.alike.read().ok().and_then(|known| known.get(&(usual, state)).copied()) {
            return known;
        }
        let shared = |name: &str| self.values(from, name) == self.values(block, name);
        let properties = Blocks::properties(self, state);
        let properties = properties.iter().filter(|(name, _)| shared(name));
        let new = properties.fold(usual, |new, (name, value)| self.with(new, name, value));
        if let Ok(mut known) = self.alike.write() {
            known.insert((usual, state), new);
        }
        new
    }
    fn air(&self, state: u32) -> bool {
        self.air.get(state as usize) == Some(&true)
    }
    fn solid(&self, state: u32) -> bool {
        self.solids()[0].contains(BlockStateId(state))
    }
    fn solid_render(&self, state: u32) -> bool {
        self.solids()[1].contains(BlockStateId(state))
    }
    fn tagged(&self, state: u32, tag: &str) -> bool {
        let state = state as usize;
        self.tags.get(tag).and_then(|bits| bits.get(state / 64)).is_some_and(|bits| bits >> (state % 64) & 1 == 1)
    }
}

// ------------------------------------------------------------------------------------------------------------ land

::std::thread_local! {
    /// The chunk that this thread fills with features.
    static FILLED: ::std::cell::Cell<Option<[i32; 2]>> = const { ::std::cell::Cell::new(None) };
}

::std::thread_local! {
    /// The dice that all features of a chunk share, for the chunk this thread is filling. The game doesn't show a mod its
    /// own: what the game's features drew from it isn't known here.
    static SHARED_DICE: RefCell<Option<(String, i64, [i32; 2], Box<dyn PieceRandom>)>> = const { RefCell::new(None) };
}

::std::thread_local! {
    /// The placed feature this thread is busy with, for the log.
    static BUSY: RefCell<Arc<str>> = RefCell::new("".into());
}

pub fn fills(chunk: [i32; 2], feature: &Arc<str>) {
    FILLED.set(Some(chunk));
    BUSY.set(feature.clone());
}

/// What the game shows a feature, and a step in the list of a placed feature. The second sees less.
pub trait Shown {
    fn block(&mut self, at: At) -> Option<BlockStateId>;
    fn set(&mut self, _: At, _: BlockStateId, _: i32) -> bool {
        false
    }
    fn can_write(&mut self, _: At) -> bool {
        false
    }
    /// Whether a place is in the chunk that is being filled or right beside it. Horizon shows nothing further away, and
    /// a feature that looks there ends.
    fn near(&mut self, at: At) -> bool;
    fn biome(&mut self, at: At) -> Option<String>;
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Option<i32>;
    fn seed(&mut self) -> Option<i64>;
    fn dimension(&mut self) -> Option<String>;
    fn bottom(&mut self) -> Option<i32>;
    fn top(&mut self) -> Option<i32>;
    fn sea_level(&mut self) -> Option<i32> {
        None
    }
}

pub struct ForFeature<'a>(pub &'a mut dyn ModFeatureWorld);

impl Shown for ForFeature<'_> {
    fn block(&mut self, at: At) -> Option<BlockStateId> {
        self.0.block(at)
    }
    fn set(&mut self, at: At, state: BlockStateId, flags: i32) -> bool {
        self.0.set_block(at, state, flags)
    }
    fn can_write(&mut self, at: At) -> bool {
        self.0.ensure_can_write(at)
    }
    fn near(&mut self, at: At) -> bool {
        self.0.ensure_can_write(at)
    }
    fn biome(&mut self, at: At) -> Option<String> {
        self.0.biome(at).map(str::to_owned)
    }
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Option<i32> {
        self.0.height(kind, x, z)
    }
    fn seed(&mut self) -> Option<i64> {
        self.0.seed()
    }
    fn dimension(&mut self) -> Option<String> {
        self.0.dimension().map(str::to_owned)
    }
    fn bottom(&mut self) -> Option<i32> {
        self.0.min_y()
    }
    fn top(&mut self) -> Option<i32> {
        self.0.max_y()
    }
    fn sea_level(&mut self) -> Option<i32> {
        self.0.sea_level()
    }
}

pub struct ForPlace<'a>(pub &'a mut dyn ModPlacementWorld);

impl Shown for ForPlace<'_> {
    fn near(&mut self, [x, _, z]: At) -> bool {
        FILLED.get().is_none_or(|chunk| (x >> 4).abs_diff(chunk[0]) <= 1 && (z >> 4).abs_diff(chunk[1]) <= 1)
    }
    fn block(&mut self, at: At) -> Option<BlockStateId> {
        self.0.block(at)
    }
    fn biome(&mut self, at: At) -> Option<String> {
        self.0.biome(at).map(str::to_owned)
    }
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Option<i32> {
        self.0.height(kind, x, z)
    }
    fn seed(&mut self) -> Option<i64> {
        self.0.seed()
    }
    fn dimension(&mut self) -> Option<String> {
        self.0.dimension().map(str::to_owned)
    }
    fn bottom(&mut self) -> Option<i32> {
        self.0.min_y()
    }
    fn top(&mut self) -> Option<i32> {
        self.0.max_y()
    }
}

/// The land around one feature.
pub struct Around<'a> {
    shown: &'a mut dyn Shown,
    maker: Arc<Maker>,
    planner: Planner,
    bottom: i32,
    top: i32,
    /// The last chunk that was asked about, and whether it's near.
    asked: Option<([i32; 2], bool)>,
}

impl<'a> Around<'a> {
    pub fn new(shown: &'a mut dyn Shown, live: &Arc<super::fnr_litho_engine::Live>) -> Self {
        let (dimension, seed) = (shown.dimension().unwrap_or_default(), shown.seed().unwrap_or_default());
        let (bottom, top) = (shown.bottom().unwrap_or(-64), shown.top().unwrap_or(319));
        let planner = Planner::new(live.clone(), dimension, seed);
        Self { shown, maker: live.maker.clone(), planner, bottom, top, asked: None }
    }

    /// The chunk that is being filled: the middle one of the three that may be written in, each way.
    fn middle(&mut self, at: At) -> [i32; 2] {
        ::core::array::from_fn(|way| {
            let axis = way * 2;
            let mut last = at;
            while (last[axis] >> 4) - (at[axis] >> 4) < 3 && {
                let mut next = last;
                next[axis] += 16;
                self.shown.near(next)
            } {
                last[axis] += 16;
            }
            (last[axis] >> 4) - 1
        })
    }

    fn shared_dice<T>(&mut self, near: At, draw: impl FnOnce(&mut dyn PieceRandom) -> T) -> Option<T> {
        let [x, z] = self.middle(near);
        let (dimension, seed) = (&self.planner.dimension, self.shown.seed()?);
        let is_it = SHARED_DICE.with_borrow(|dice| {
            dice.as_ref().is_some_and(|dice| dice.0 == *dimension && dice.1 == seed && dice.2 == [x, z])
        });
        if !is_it {
            let new = self.planner.layouts()?.region_random(ChunkPos::new(x, z));
            SHARED_DICE.set(Some((self.planner.dimension.clone(), seed, [x, z], new)));
        }
        SHARED_DICE.with_borrow_mut(|dice| dice.as_mut().map(|dice| draw(&mut *dice.3)))
    }

    pub fn planner(&mut self) -> &mut Planner {
        &mut self.planner
    }

    /// Puts down a block of a building: the blocks around it aren't told.
    pub fn put(&mut self, at: At, state: u32) -> bool {
        self.reaches(at) && self.shown.set(at, BlockStateId(state), 18)
    }

    /// `WorldGenRegion.ensureCanWrite`: whoever wants to write too far away gets a line in the log.
    pub fn reaches(&mut self, at: At) -> bool {
        self.reaches_as(at, "BlockPos")
    }

    /// `kind` is what Java calls the place in that line.
    fn reaches_as(&mut self, at: At, kind: &str) -> bool {
        let near = self.near(at[0], at[2]);
        if !near && !super::fnr_litho_waiting::arrives() {
            let ([x, y, z], [cx, cz]) = (at, [at[0] >> 4, at[2] >> 4]);
            BUSY.with_borrow(|name| {
                ::log::error!(
                    "Detected setBlock in a far chunk [{cx}, {cz}], pos: {kind}{{x={x}, y={y}, z={z}}}, status: minecraft:features, \
                     currently generating: ResourceKey[minecraft:worldgen/placed_feature / {name}]"
                );
            });
        }
        near
    }

    /// Whether this chunk can be written in, only asked.
    pub fn open(&mut self, chunk: [i32; 2]) -> bool {
        self.near(chunk[0] << 4, chunk[1] << 4)
    }

    fn near(&mut self, x: i32, z: i32) -> bool {
        let chunk = [x >> 4, z >> 4];
        match self.asked {
            Some((asked, near)) if asked == chunk => near,
            _ => {
                let near = self.shown.near([x, self.bottom, z]);
                self.asked = Some((chunk, near));
                near
            }
        }
    }
}

fn direction(side: Side) -> Direction {
    match side {
        Side::Down => Direction::Down,
        Side::Up => Direction::Up,
        Side::North => Direction::North,
        Side::South => Direction::South,
        Side::West => Direction::West,
        Side::East => Direction::East,
    }
}

fn side(direction: Direction) -> Side {
    match direction {
        Direction::Down => Side::Down,
        Direction::Up => Side::Up,
        Direction::North => Side::North,
        Direction::South => Side::South,
        Direction::West => Side::West,
        Direction::East => Side::East,
    }
}

fn top(kind: HeightmapType) -> Top {
    match kind {
        HeightmapType::WorldSurfaceWg => Top::WorldSurfaceWg,
        HeightmapType::WorldSurface => Top::WorldSurface,
        HeightmapType::OceanFloorWg => Top::OceanFloorWg,
        HeightmapType::OceanFloor => Top::OceanFloor,
        HeightmapType::MotionBlocking => Top::MotionBlocking,
        HeightmapType::MotionBlockingNoLeaves => Top::MotionBlockingNoLeaves,
    }
}

pub fn heights(top: Top) -> HeightmapType {
    match top {
        Top::WorldSurfaceWg => HeightmapType::WorldSurfaceWg,
        Top::WorldSurface => HeightmapType::WorldSurface,
        Top::OceanFloorWg => HeightmapType::OceanFloorWg,
        Top::OceanFloor => HeightmapType::OceanFloor,
        Top::MotionBlocking => HeightmapType::MotionBlocking,
        Top::MotionBlockingNoLeaves => HeightmapType::MotionBlockingNoLeaves,
    }
}

impl Land for Around<'_> {
    fn blocks(&self) -> &dyn Blocks {
        &self.maker.shared.table
    }
    fn state(&mut self, at: At) -> u32 {
        if at[1] < self.bottom || at[1] > self.top {
            return self.blocks().usual("minecraft:void_air");
        }
        // In Java the bare land is already there further away. Horizon shows nothing, so it's worked out: a building that is
        // cut off there joins its fences to the rock.
        if !self.near(at[0], at[2]) {
            let bare = self.planner.bare(at);
            return bare.0;
        }
        self.shown.block(at).map_or(0, |state| state.0)
    }
    fn set(&mut self, at: At, state: u32) -> bool {
        self.reaches(at) && self.shown.set(at, BlockStateId(state), 2)
    }
    fn set_walking(&mut self, at: At, state: u32) -> bool {
        self.reaches_as(at, "MutableBlockPos") && self.shown.set(at, BlockStateId(state), 2)
    }
    fn can_write(&mut self, at: At) -> bool {
        self.reaches_as(at, "MutableBlockPos") && self.shown.can_write(at)
    }
    fn biome(&mut self, at: At) -> String {
        if !self.near(at[0], at[2]) {
            return self.planner.biome_at(at);
        }
        self.shown.biome(at).unwrap_or_default()
    }
    fn height(&mut self, top: Top, x: i32, z: i32) -> i32 {
        if self.near(x, z) { self.shown.height(heights(top), x, z).unwrap_or(0) } else { self.bottom }
    }
    fn seed(&mut self) -> i64 {
        self.shown.seed().unwrap_or(0)
    }
    fn bottom(&mut self) -> i32 {
        self.bottom
    }
    fn top(&mut self) -> i32 {
        self.top
    }
    fn holds(&mut self, at: At, side: Side) -> bool {
        let shared = self.maker.shared.clone();
        shared.holds(self, at, direction(side))
    }
    fn loot(&mut self, at: At, table: &str, seed: i64) -> bool {
        let state = self.state(at);
        let name = self.maker.shared.table.name(state);
        let Some(kind) = container(self.maker.shared.table.registry.template(name)) else { return false };
        super::fnr_litho_waiting::loot(&self.planner.dimension, at, kind, table, seed);
        true
    }
    fn spawner(&mut self, at: At, creature: &str) -> bool {
        let state = self.state(at);
        let there = self.maker.shared.table.registry.template(self.maker.shared.table.name(state)) == "minecraft:spawner";
        if there {
            super::fnr_litho_waiting::spawner(&self.planner.dimension, at, creature);
        }
        there
    }
    fn meet(&mut self, at: At, side: Side) {
        let shared = self.maker.shared.clone();
        let Some(rules) = shared.rules() else { return };
        for later in super::fnr_litho_shapes::at_edge(rules, self, at, direction(side)) {
            super::fnr_litho_waiting::later(&self.planner.dimension, later);
        }
    }
    fn look_around(&mut self, at: At) {
        let shared = self.maker.shared.clone();
        let Some(rules) = shared.rules() else { return };
        for later in super::fnr_litho_shapes::look_around(rules, self, at) {
            super::fnr_litho_waiting::later(&self.planner.dimension, later);
        }
    }
    fn shared_number(&mut self, near: At, bound: i32) -> i32 {
        self.shared_dice(near, |dice| dice.int(bound)).unwrap_or_default()
    }
    fn shared_coin(&mut self, near: At) -> bool {
        self.shared_dice(near, |dice| dice.boolean()).unwrap_or_default()
    }
    fn later(&mut self, at: At, fluid: bool, name: &str, delay: i32) {
        let later = super::fnr_litho_shapes::Later { fluid, name: name.to_owned(), at, delay };
        super::fnr_litho_waiting::later(&self.planner.dimension, later);
    }
    fn mark(&mut self, at: At) {
        // In land that is there already nobody listens to that, in the game itself as well.
        if (self.bottom()..=self.top()).contains(&at[1]) && !super::fnr_litho_waiting::arrives() {
            super::fnr_litho_waiting::mark(&self.planner.dimension, at);
        }
    }
    fn tick(&mut self, at: At, state: u32) {
        let shared = self.maker.shared.clone();
        let block = shared.table.name(state).to_owned();
        let fluid = shared.table.registry.state(BlockStateId(state)).and_then(|state| FluidState::from_block(state).ok());
        let fluid = fluid.map(|fluid| fluid.kind().name().to_owned()).filter(|name| name != "minecraft:empty");
        let near = self.near(at[0], at[2]);
        for (fluid, name) in [Some((false, block)), fluid.map(|name| (true, name))].into_iter().flatten() {
            let later = super::fnr_litho_shapes::Later { fluid, name, at, delay: 0 };
            super::fnr_litho_waiting::now(&self.planner.dimension, later, near);
        }
    }
    fn bees(&mut self, at: At, ticks: &[i32]) {
        super::fnr_litho_waiting::bees(&self.planner.dimension, at, ticks);
    }
    fn sea_level(&mut self) -> i32 {
        self.shown.sea_level().unwrap_or_else(|| self.planner.sea_level())
    }
    fn structure_in(&mut self, structure: Option<&str>, low: At, high: At) -> bool {
        self.planner.structure_in(structure, low, high)
    }
}

/// The block entity of a block that has loot in it: a chest and the like, or suspicious sand.
fn container(block: &str) -> Option<&'static str> {
    Some(match block {
        "minecraft:chest" => "minecraft:chest",
        "minecraft:trapped_chest" => "minecraft:trapped_chest",
        "minecraft:barrel" => "minecraft:barrel",
        "minecraft:dispenser" => "minecraft:dispenser",
        "minecraft:dropper" => "minecraft:dropper",
        "minecraft:hopper" => "minecraft:hopper",
        "minecraft:crafter" => "minecraft:crafter",
        "minecraft:suspicious_sand" | "minecraft:suspicious_gravel" => "minecraft:brushable_block",
        "minecraft:decorated_pot" => "minecraft:decorated_pot",
        name if name.ends_with("shulker_box") => "minecraft:shulker_box",
        name if name.ends_with("copper_chest") => "minecraft:copper_chest",
        _ => return None,
    })
}

impl Ground for Around<'_> {
    fn plan(&mut self) -> &mut dyn Plan {
        &mut self.planner
    }
    fn land(&mut self) -> &mut dyn Land {
        self
    }
}

// ------------------------------------------------------------------------------------- the game's own way of looking

/// How blocks stand and hold on to each other.
struct Behaviour {
    support: Arc<BlockSupportRegistry<'static>>,
    survival: BlockSurvivalRegistry<'static>,
}

/// What everything that reads the land needs.
pub struct Shared {
    pub table: Table,
    biomes: BTreeMap<String, BiomeId>,
    tags: BTreeMap<String, Vec<String>>,
    fluid_tags: BTreeMap<String, Vec<String>>,
    behaviour: OnceLock<Option<Behaviour>>,
    /// The game's rules of what a block does to the one beside it.
    rules: OnceLock<Option<::horizon_world::level::Behaviours>>,
    warned: Mutex<BTreeSet<String>>,
}

macro_rules! rules {
    ($asked:expr, $($name:ident)+) => {
        match $asked {
            $(stringify!($name) => Some(SurvivalRule::$name),)+
            _ => None,
        }
    };
}

/// What the game's list says a block needs to stay where it is.
fn rule(value: &Value) -> Option<SurvivalRule> {
    let Some(name) = value.as_str() else {
        return Some(SurvivalRule::GrowingPlantFamily {
            head: value["head"].as_str()?.to_owned(),
            body: value["body"].as_str()?.to_owned(),
            direction: if value["direction"] == "up" { Direction::Up } else { Direction::Down },
            kelp: value["kelp"].as_bool() == Some(true),
        });
    };
    if let Some(tag) = name.strip_prefix("TagBelow:") {
        return Some(SurvivalRule::TagBelow(tag.to_owned()));
    }
    rules!(name, Fire Cactus Path Mushroom Multiface Vine HangingMoss SnowLayer SeaPickle Bell GrowingPlant
        MangrovePropagule Speleothem Scaffolding PistonHead ChorusPlant ChorusFlower PitcherCrop SugarCane LilyPad Frogspawn
        SporeBlossom SmallDripleaf TallSeagrass BigDripleaf BigDripleafStem Farmland Cocoa Crop DoublePlant Door CactusFlower
        Seagrass BubbleColumn RedstoneWire Always SolidBelow SolidBehind NonAirBelow MossCarpet CenterBelow Lantern FullAbove
        FullBehind RigidOrCenterBelow RigidBelow FullBelow CenterAbove FaceAttached SupportsBamboo)
}

impl Shared {
    /// Says it once: land is made of many blocks.
    fn warn(&self, text: String) {
        if super::fnr_litho_engine::lock(&self.warned).insert(text.clone()) {
            ::log::warn!("Lithostitched: {text}");
        }
    }

    fn behaviour(&self) -> Option<&Behaviour> {
        let read = || -> ::core::result::Result<Behaviour, Box<dyn ::std::error::Error>> {
            let (table, blocks) = (&self.table, self.table.dir.join("blocks"));
            let registry = table.registry;
            let json = |name: &str| -> ::core::result::Result<Value, Box<dyn ::std::error::Error>> {
                Ok(::mod_lithostitched::serde_json::from_str(&::std::fs::read_to_string(blocks.join(name))?)?)
            };
            let (collisions, properties) = table.properties()?;
            let support = BlockTableFile::open(&blocks.join("cached-support.nbt"), registry)?;
            let support = Arc::new(BlockSupportRegistry::from_table(support.table("support")?)?);
            let collision = Arc::new(BlockCollisionRegistry::new(Arc::new(collisions))?);
            let mut rules = BTreeMap::new();
            for (name, value) in json("survival-rules.json")?.as_object().into_iter().flatten() {
                rules.insert(name.clone(), rule(value).ok_or_else(|| format!("unknown survival rule {value}"))?);
            }
            let extra = json("survival-extra-definitions.json")?;
            let definitions = SurvivalDefinitions {
                rules,
                ignition_odds: ::mod_lithostitched::serde_json::from_value(extra["ignition_odds"].clone())?,
                fence_gates: ::mod_lithostitched::serde_json::from_value(extra["fence_gates"].clone())?,
            };
            let survival = BlockSurvivalRegistry::new(
                registry,
                &properties,
                support.clone(),
                collision,
                &definitions,
                &self.tags,
                &self.fluid_tags,
                // Another mod may say what a plant stands on. Only plants ask that, as in the game's own land.
                self.rules().map(::horizon_world::level::Behaviours::states_asking_their_ground).unwrap_or_default(),
            )?;
            Ok(Behaviour { support, survival })
        };
        let behaviour = self.behaviour.get_or_init(|| {
            read().map_err(|error| ::log::warn!("Lithostitched: how blocks hold on to each other: {error}")).ok()
        });
        behaviour.as_ref()
    }

    fn rules(&self) -> Option<&::horizon_world::level::Behaviours> {
        let read = || {
            let root = self.table.dir.parent().unwrap_or(&self.table.dir);
            let rules = ::horizon_world::level::Behaviours::load(self.table.registry, root);
            rules.map_err(|error| ::log::warn!("Lithostitched: what blocks do to each other: {error}")).ok()
        };
        self.rules.get_or_init(read).as_ref()
    }

    /// Which blocks something may be put in the place of, and which hide everything behind them.
    pub fn kinds(&self) -> Read<[BoundBlockProperty; 2]> {
        let known = self.table.known()?;
        Ok([known.1.bind(BlockProperty::Replaceable), known.1.bind(BlockProperty::SolidRender)])
    }

    /// `MultifaceBlock.canAttachTo` for what is beside `at` on that side.
    fn holds(self: &Arc<Self>, land: &mut dyn Land, at: At, side: Direction) -> bool {
        let Some(behaviour) = self.behaviour() else { return false };
        let answer = behaviour.survival.can_attach_to(&mut Through::new(land, self, at), at, side);
        answer.unwrap_or_else(|error| {
            self.warn(format!("whether a block holds another: {error:?}"));
            false
        })
    }
}

/// A land of ours for the game's own providers and predicates.
pub struct Through<'a> {
    land: &'a mut dyn Land,
    shared: &'a Arc<Shared>,
    /// Where the feature is.
    at: At,
    bottom: i32,
    top: i32,
    /// What of ours is in the game's piece that looks at this land.
    asked: Option<&'a dyn AnswersTags>,
}

type Answer<T> = ::core::result::Result<T, PlacementQueryError>;

impl<'a> Through<'a> {
    pub fn new(land: &'a mut dyn Land, shared: &'a Arc<Shared>, at: At) -> Self {
        let (bottom, top) = (land.bottom(), land.top());
        Self { land, shared, at, bottom, top, asked: None }
    }
    pub fn asking(self, asked: &'a dyn AnswersTags) -> Self {
        Self { asked: Some(asked), ..self }
    }
    fn fluid(&mut self, at: At) -> Answer<FluidState> {
        let state = BlockStateId(self.land.state(at));
        let state = self.shared.table.registry.state(state).ok_or(PlacementQueryError::Unavailable)?;
        FluidState::from_block(state).map_err(|error| PlacementQueryError::Failed(error.to_string()))
    }
    fn sturdy(&mut self, at: At, side: Direction, support: SupportType) -> Answer<bool> {
        let state = BlockStateId(self.land.state(at));
        self.sturdy_as(state, at, side, support)
    }
    fn sturdy_as(&mut self, state: BlockStateId, at: At, side: Direction, support: SupportType) -> Answer<bool> {
        let behaviour = self.shared.behaviour().ok_or(PlacementQueryError::Unavailable)?;
        let answer = behaviour.support.is_face_sturdy(self, state, at, side, support);
        answer.map_err(|error| PlacementQueryError::Failed(format!("{error:?}")))
    }
}

impl FeatureWorld for Through<'_> {
    type Error = PlacementQueryError;
    fn block(&mut self, at: At) -> Answer<BlockStateId> {
        Ok(BlockStateId(self.land.state(at)))
    }
    fn set_block(&mut self, at: At, state: BlockStateId, _: i32) -> Answer<bool> {
        Ok(self.land.set(at, state.0))
    }
}

/// While land is made no box with a shulker and no piston is halfway.
impl DynamicSupportWorld for Through<'_> {
    type Error = PlacementQueryError;
    fn shulker_is_closed(&mut self, _: At) -> Answer<Option<bool>> {
        Ok(None)
    }
    fn moving_piston_shape(&mut self, _: At) -> Answer<Option<::horizon_core::geometry::VoxelShape>> {
        Ok(None)
    }
}

impl DynamicCollisionWorld for Through<'_> {
    fn shulker_collision_state(&mut self, _: At) -> Answer<Option<ShulkerCollisionState>> {
        Ok(None)
    }
}

impl SurvivalWorld for Through<'_> {
    fn fluid_state(&mut self, at: At) -> Answer<FluidState> {
        self.fluid(at)
    }
    /// There's no light yet.
    fn raw_brightness(&mut self, _: At, _: i32) -> Answer<i32> {
        Ok(0)
    }
    fn block_state(&mut self, at: At) -> Answer<BlockStateId> {
        Ok(BlockStateId(self.land.state(at)))
    }
}

impl PlacementContext for Through<'_> {
    fn update_shape_at_face(&mut self, at: At, side: Direction, _: i32) -> Answer<()> {
        self.land.meet(at, self::side(side));
        Ok(())
    }
    fn store_beehive_occupants(&mut self, at: At, ticks: &[i32]) -> Answer<()> {
        self.land.bees(at, ticks);
        Ok(())
    }
    fn ensure_can_write(&mut self, at: At) -> Answer<bool> {
        Ok(self.land.can_write(at))
    }
    fn block_registry(&self) -> Option<&BlockRegistry> {
        Some(self.shared.table.registry)
    }
    fn block_state(&mut self, at: At) -> Answer<BlockStateId> {
        Ok(BlockStateId(self.land.state(at)))
    }
    fn block_matches_tag(&mut self, at: At, tag: &str) -> Answer<bool> {
        if let Some(answer) = self.asked.and_then(|asked| asked.tag(tag, self.land, at)) {
            return Ok(answer);
        }
        let state = self.land.state(at);
        Ok(self.shared.table.tagged(state, tag))
    }
    fn world_seed(&mut self) -> Answer<i64> {
        Ok(self.land.seed())
    }
    fn sea_level(&mut self) -> Answer<i32> {
        Ok(self.land.sea_level())
    }
    fn biome_identity(&mut self, at: At) -> Answer<BiomeId> {
        let name = self.land.biome(at);
        self.shared.biomes.get(&name).copied().ok_or(PlacementQueryError::Unavailable)
    }
    fn block_survives(&mut self, state: BlockStateId, at: At) -> Answer<bool> {
        let behaviour = self.shared.behaviour().ok_or(PlacementQueryError::Unavailable)?;
        let answer = behaviour.survival.can_survive(self, state, at);
        answer.map_err(|error| PlacementQueryError::Failed(format!("{error:?}")))
    }
    fn face_sturdy(&mut self, at: At, side: Direction) -> Answer<bool> {
        self.sturdy(at, side, SupportType::Full)
    }
    fn state_face_sturdy(&mut self, state: BlockStateId, at: At, side: Direction) -> Answer<bool> {
        self.sturdy_as(state, at, side, SupportType::Full)
    }
    fn attachment_at(&mut self, at: At, side: Direction) -> Answer<bool> {
        let behaviour = self.shared.behaviour().ok_or(PlacementQueryError::Unavailable)?;
        let answer = behaviour.survival.can_attach_to(self, at, side);
        answer.map_err(|error| PlacementQueryError::Failed(format!("{error:?}")))
    }
    fn water_at(&mut self, at: At) -> Answer<bool> {
        Ok(matches!(self.fluid(at)?.kind, ::horizon_world::fluid::FluidKind::Water | ::horizon_world::fluid::FluidKind::FlowingWater))
    }
    fn can_occlude(&mut self, state: BlockStateId) -> Answer<bool> {
        let known = self.shared.table.known().map_err(PlacementQueryError::Failed)?;
        Ok(known.1.definition(&self.shared.table.name(state.0)).is_some_and(|block| block.can_occlude))
    }
    fn schedule_block_tick(&mut self, at: At, state: BlockStateId, delay: i32) -> Answer<()> {
        self.land.later(at, false, self.shared.table.name(state.0), delay);
        Ok(())
    }
    fn schedule_fluid_tick(&mut self, at: At, fluid: ::horizon_world::fluid::FluidKind, delay: i32) -> Answer<()> {
        self.land.later(at, true, fluid.name(), delay);
        Ok(())
    }
    fn mark_postprocessing(&mut self, at: At) -> Answer<()> {
        self.land.mark(at);
        Ok(())
    }
    /// While land is made nothing drops.
    fn destroy_block_without_entity(&mut self, at: At, _: bool) -> Answer<bool> {
        let air = self.land.blocks().usual("minecraft:air");
        Ok(self.land.set(at, air))
    }
    fn next_world_boolean(&mut self) -> Answer<bool> {
        Ok(self.land.shared_coin(self.at))
    }
    fn next_world_int(&mut self, bound: i32) -> Answer<i32> {
        Ok(self.land.shared_number(self.at, bound))
    }
    fn center_sturdy(&mut self, at: At, side: Direction) -> Answer<bool> {
        self.sturdy(at, side, SupportType::Center)
    }
    /// No creature is in the way while land is made.
    fn unobstructed_block(&mut self, _: At) -> Answer<bool> {
        Ok(true)
    }
    fn fluid_state(&mut self, at: At) -> Answer<FluidState> {
        self.fluid(at)
    }
    fn max_y(&mut self) -> Answer<i32> {
        Ok(self.top)
    }
    fn min_y(&mut self) -> Answer<i32> {
        Ok(self.bottom)
    }
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Answer<i32> {
        Ok(self.land.height(top(kind), x, z))
    }
    fn generation(&self) -> WorldGenerationContext {
        WorldGenerationContext::new(self.bottom, self.top - self.bottom + 1, 63)
    }
    fn predicate_generation(&mut self) -> Answer<WorldGenerationContext> {
        Ok(WorldGenerationContext::new(self.bottom, self.top - self.bottom + 1, self.land.sea_level()))
    }
}

/// Our numbers by chance for the game.
pub struct Drawn<'a>(pub &'a mut dyn Dice);

/// The game's own pieces that get these numbers never ask for a new row of them.
pub struct Never<'a>(::core::marker::PhantomData<fn() -> Drawn<'a>>);

const NEVER: &str = "nobody asks for a new row of numbers here";

impl<'a> PositionalRandom for Never<'a> {
    type Source = Drawn<'a>;
    fn at(&self, _: BlockPos) -> Drawn<'a> {
        unreachable!("{NEVER}")
    }
    fn from_seed(&self, _: i64) -> Drawn<'a> {
        unreachable!("{NEVER}")
    }
    fn from_hash_of(&self, _: &str) -> Drawn<'a> {
        unreachable!("{NEVER}")
    }
    fn from_hash_of_utf16(&self, _: &[u16]) -> Drawn<'a> {
        unreachable!("{NEVER}")
    }
}

impl<'a> RandomSource for Drawn<'a> {
    type Positional = Never<'a>;
    fn set_seed(&mut self, _: i64) {
        unreachable!("{NEVER}")
    }
    fn next_int(&mut self) -> i32 {
        self.0.int()
    }
    fn next_int_bound(&mut self, bound: i32) -> ::core::result::Result<i32, InvalidBound> {
        if bound > 0 { Ok(self.0.below(bound)) } else { Err(InvalidBound) }
    }
    fn next_long(&mut self) -> i64 {
        self.0.long()
    }
    fn next_boolean(&mut self) -> bool {
        self.0.boolean()
    }
    fn next_float(&mut self) -> f32 {
        self.0.float()
    }
    fn next_double(&mut self) -> f64 {
        self.0.double()
    }
    fn next_gaussian(&mut self) -> f64 {
        self.0.gaussian()
    }
    fn fork_positional(&mut self) -> Never<'a> {
        Never(::core::marker::PhantomData)
    }
    fn fork(&mut self) -> Self {
        unreachable!("{NEVER}")
    }
}

/// The game's numbers for ours.
pub struct Given<'a>(pub &'a mut dyn ModFeatureRandom);

impl Dice for Given<'_> {
    fn below(&mut self, bound: i32) -> i32 {
        if bound > 0 { self.0.next_int_bound(bound) } else { 0 }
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

struct TheirProvider(BlockStateProvider, Arc<Shared>, Option<Asked>);

impl Provider for TheirProvider {
    fn state(&self, land: &mut dyn Land, dice: &mut dyn Dice, at: At) -> u32 {
        let state = match &self.2 {
            None => self.0.get_state(&mut Through::new(land, &self.1, at), &mut Drawn(dice), at),
            Some(asked) => {
                let answers = Answers::new(asked, dice);
                self.0.get_state(&mut Through::new(land, &self.1, at).asking(&answers), &mut Drawn(&mut Told(&answers)), at)
            }
        };
        match state {
            Ok(state) => state.0,
            Err(error) => {
                self.1.warn(format!("a block state provider: {error:?}"));
                land.state(at)
            }
        }
    }
}

struct TheirPredicate(BlockPredicate, Arc<Shared>);

impl Predicate for TheirPredicate {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        self.0.test(&mut Through::new(land, &self.1, at), at).unwrap_or_else(|error| {
            self.1.warn(format!("a block predicate: {error}"));
            false
        })
    }
}

struct TheirInts(IntProvider);

impl Ints for TheirInts {
    fn sample(&self, dice: &mut dyn Dice) -> i32 {
        self.0.sample(&mut Drawn(dice)).unwrap_or_else(|_| self.0.bounds()[0])
    }
    fn least(&self) -> i32 {
        self.0.bounds()[0]
    }
    fn most(&self) -> i32 {
        self.0.bounds()[1]
    }
}

struct TheirFloats(FloatProvider);

impl Floats for TheirFloats {
    fn sample(&self, dice: &mut dyn Dice) -> f32 {
        self.0.sample(&mut Drawn(dice))
    }
    fn least(&self) -> f32 {
        self.0.bounds()[0]
    }
    fn most(&self) -> f32 {
        self.0.bounds()[1]
    }
}

// ------------------------------------------------------------------------------------------------- reading of it all

/// Reads the pieces that the game itself has.
pub struct Maker {
    pub shared: Arc<Shared>,
    /// Made when the first piece needs it: most worlds have none.
    bindings: OnceLock<Read<StateProviderBindings<'static>>>,
    providers: Mutex<Arc<StateProviderCatalog>>,
    /// What trees ask of blocks.
    trees: OnceLock<Arc<TreeBlocks>>,
    /// The tags of blocks and of biomes, in the order of their files.
    biome_tags: BTreeMap<String, Vec<String>>,
    conditions: OnceLock<MaterialConditionRegistry>,
}

fn failed(error: impl ::core::fmt::Debug) -> String {
    format!("{error:?}")
}

impl Maker {
    pub fn new(dir: &Path, registry: &'static BlockRegistry, world: &mut World) -> Read<Self> {
        let blocks: BTreeSet<&str> = registry.block_names().collect();
        let known = |world: &World, kind: &str, there: &dyn Fn(&str) -> bool| -> BTreeMap<String, Vec<String>> {
            let names = |tag: &String| world.tag(kind, tag).into_iter().filter(|name| there(name)).collect();
            world.tag_names(kind).into_iter().map(|tag| (tag.clone(), names(&tag))).collect()
        };
        let tags = known(world, "block", &|name| blocks.contains(name));
        let fluids = ["minecraft:water", "minecraft:flowing_water", "minecraft:lava", "minecraft:flowing_lava"];
        let fluid_tags = known(world, "fluid", &|name| fluids.contains(&name));
        let names = world.registry("biomes").ids();
        let biomes: BTreeMap<String, BiomeId> =
            names.into_iter().enumerate().map(|(number, name)| (name, BiomeId(number as u32))).collect();
        let biome_tags = known(world, "worldgen/biome", &|name| biomes.contains_key(name));
        let table = Table::new(dir, registry, &tags);
        let providers = StateProviderCatalog::from_resources(&world.registry("state_providers").texts()).map_err(failed)?;
        let warned = Mutex::default();
        let shared = Shared { table, biomes, tags, fluid_tags, behaviour: OnceLock::new(), rules: OnceLock::new(), warned };
        Ok(Self { shared: Arc::new(shared), bindings: OnceLock::new(), providers: Mutex::new(Arc::new(providers)), trees: OnceLock::new(), biome_tags, conditions: OnceLock::new() })
    }

    fn bindings(&self) -> Read<&StateProviderBindings<'static>> {
        self.bindings.get_or_init(|| self.bind()).as_ref().map_err(Clone::clone)
    }

    fn bind(&self) -> Read<StateProviderBindings<'static>> {
        let registry = self.shared.table.registry;
        let integers = self.integers();
        let known = self.shared.table.known()?;
        let biomes = BiomePredicateBindings::new(&self.shared.biomes, &self.biome_tags).map_err(failed)?;
        let bindings = StateProviderBindings::new(registry, integers, &self.shared.tags)
            .and_then(|bindings| bindings.with_block_properties(&known.1))
            .and_then(|bindings| bindings.with_fluid_tags(&self.shared.fluid_tags))
            .map_err(failed)?;
        Ok(bindings.with_biomes(Arc::new(biomes)))
    }

    /// The properties of blocks that are numbers.
    fn integers(&self) -> BTreeSet<(String, String)> {
        let registry = self.shared.table.registry;
        let mut integers: BTreeMap<(&str, &str), bool> = BTreeMap::new();
        for number in 0..registry.len() {
            let Some(state) = registry.state(BlockStateId(number as u32)) else { continue };
            for (key, value) in &state.properties {
                let digits = value.trim_start_matches('-');
                let whole = !value.is_empty() && digits.bytes().all(|letter| letter.is_ascii_digit());
                *integers.entry((state.name.as_str(), key.as_str())).or_insert(true) &= whole;
            }
        }
        let integers = integers.into_iter().filter(|(_, whole)| *whole);
        integers.map(|((block, key), _)| (block.to_owned(), key.to_owned())).collect()
    }

    pub fn their_provider(&self, value: &Value) -> Read<BlockStateProvider> {
        let catalog = super::fnr_litho_engine::lock(&self.providers).clone();
        catalog.provider(&value.to_string(), self.bindings()?).map_err(failed)
    }

    /// One of the game's own features, for the moss under a pale tree.
    pub fn their_feature(&self, value: &Value) -> Read<FeatureDefinition> {
        let registry = self.shared.table.registry;
        let known = self.shared.table.known()?;
        let read = || -> ::core::result::Result<FeatureDefinition, Box<dyn ::std::error::Error>> {
            let file = ::std::fs::read_to_string(self.shared.table.dir.join("blocks/placement-definitions.json"))?;
            let file: Value = ::mod_lithostitched::serde_json::from_str(&file)?;
            let names = |key: &str| ::mod_lithostitched::serde_json::from_value::<BTreeSet<String>>(file[key].clone());
            let placement =
                BlockPlacementBindings::new(registry, &known.1, &names("double_plants")?, &names("mossy_carpets")?)?;
            let catalog = StateProviderCatalog::from_resources(&BTreeMap::new())?;
            let bindings = FeatureBlockBindings::with_tags(registry, self.integers(), &self.shared.tags)?
                .with_fluid_tags(&self.shared.fluid_tags)?
                .with_block_properties(&known.1)?
                .with_state_providers(self.bind()?, catalog, placement)?;
            Ok(FeatureDefinition::from_json_with_blocks(&value.to_string(), &bindings)?)
        };
        read().map_err(|error| error.to_string())
    }

    pub fn tree_blocks(&self) -> Read<Arc<TreeBlocks>> {
        if let Some(blocks) = self.trees.get() {
            return Ok(blocks.clone());
        }
        let blocks = Arc::new(TreeBlocks::build(&self.shared).map_err(failed)?);
        Ok(self.trees.get_or_init(|| blocks).clone())
    }

    /// The pickers by name, once ours in them are written in the game's own words.
    pub fn set_providers(&self, texts: &BTreeMap<String, String>) {
        match StateProviderCatalog::from_resources(texts) {
            Ok(new) => *super::fnr_litho_engine::lock(&self.providers) = Arc::new(new),
            Err(error) => ::log::warn!("Lithostitched: block state providers: {error:?}"),
        }
    }

    fn list(&self, value: &Value, tags: &BTreeMap<String, Vec<String>>, there: &dyn Fn(&str) -> bool) -> Read<Vec<String>> {
        if let Some(tag) = value.as_str().and_then(|text| text.strip_prefix('#')) {
            return tags.get(&full(tag)).cloned().ok_or_else(|| format!("Unknown tag {tag}"));
        }
        let names: Vec<&Value> = value.as_array().map_or_else(|| vec![value], |list| list.iter().collect());
        let name = |value: &Value| {
            let name = full(value.as_str().ok_or_else(|| format!("Not a name: {value}"))?);
            if there(&name) { Ok(name) } else { Err(format!("Unknown name {name}")) }
        };
        names.into_iter().map(name).collect()
    }
}

impl ::mod_lithostitched::land::Maker for Maker {
    fn provider(&self, value: &Value) -> Read<Arc<dyn Provider>> {
        let (value, asked) = match Asked::read(self, value)? {
            Some((value, asked)) => (Cow::Owned(value), Some(asked)),
            None => (Cow::Borrowed(value), None),
        };
        Ok(Arc::new(TheirProvider(self.their_provider(&value)?, self.shared.clone(), asked)))
    }
    fn predicate(&self, value: &Value) -> Read<Arc<dyn Predicate>> {
        let predicate = BlockPredicate::from_json_with_blocks(&value.to_string(), self.bindings()?).map_err(failed)?;
        Ok(Arc::new(TheirPredicate(predicate, self.shared.clone())))
    }
    fn ints(&self, value: &Value) -> Read<Arc<dyn Ints>> {
        Ok(Arc::new(TheirInts(IntProvider::from_json(&value.to_string()).map_err(failed)?)))
    }
    fn floats(&self, value: &Value) -> Read<Arc<dyn Floats>> {
        Ok(Arc::new(TheirFloats(FloatProvider::from_json(&value.to_string()).map_err(failed)?)))
    }
    fn blocks(&self, value: &Value) -> Read<Arc<Vec<String>>> {
        self.list(value, &self.shared.tags, &|name| self.is_block(name)).map(Arc::new)
    }
    fn biomes(&self, value: &Value) -> Read<Arc<BTreeSet<String>>> {
        let names = self.list(value, &self.biome_tags, &|name| self.shared.biomes.contains_key(name))?;
        Ok(Arc::new(names.into_iter().collect()))
    }
    fn is_block(&self, name: &str) -> bool {
        self.shared.table.registry.default_state(name).is_some()
    }
    fn states(&self, name: &str) -> Vec<(u32, Value)> {
        let registry = self.shared.table.registry;
        let all = (0..registry.len() as u32).filter_map(|number| Some((number, registry.state(BlockStateId(number))?)));
        all.filter(|(_, state)| state.name == name)
            .map(|(number, state)| {
                let properties: BTreeMap<String, String> =
                    state.properties.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
                (number, json!({"id": name, "properties": properties}))
            })
            .collect()
    }
    fn state(&self, value: &Value) -> Read<()> {
        let codec = BlockStateJsonCodec::new(&self.shared.table.registry, BTreeSet::new()).map_err(failed)?;
        codec.decode(&value.to_string(), false).map(|_| ()).map_err(failed)
    }
    fn condition(&self, value: &Value) -> Read<()> {
        if self.conditions.get().is_none() {
            let biomes = self.shared.biomes.keys().cloned().collect();
            let known = MaterialConditionRegistry::from_json_with_biome_tags(&BTreeMap::new(), &biomes, &self.biome_tags).map_err(failed)?;
            let _ = self.conditions.set(known);
        }
        self.conditions.get().map_or(Ok(()), |known| known.decode(&value.to_string()).map(|_| ()).map_err(failed))
    }
}

/// The game's own way of finding the closest point.
pub struct Points;

struct Closest(ClimateIndex<usize>);

impl Lists for Points {
    fn list(&self, points: Vec<Point>) -> Read<Arc<dyn Nearest>> {
        let entry = |(number, point): (usize, Point)| {
            let coordinates = point.sides.map(|(from, to)| Parameter::new(from, to));
            (ParameterPoint { coordinates, offset: point.offset }, number)
        };
        let points = points.into_iter().enumerate().map(entry).collect();
        Ok(Arc::new(Closest(ClimateIndex::new(points).map_err(failed)?)))
    }
}

impl Nearest for Closest {
    fn nearest(&self, climate: Climate) -> usize {
        let [temperature, humidity, continentalness, erosion, depth, weirdness] = climate;
        let target = TargetPoint { temperature, humidity, continentalness, erosion, depth, weirdness };
        self.0.searcher().find(target).copied().unwrap_or(0)
    }
}
