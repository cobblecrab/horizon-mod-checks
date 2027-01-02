// Structures of the game's own kinds that need something of this mod: a condition that decides where they stand, block
// changers, or lists of buildings (`fnr_litho_others`). Where it can, the game's own code makes them, from a small list
// that only knows the one.
use ::horizon_world::heightmap::HeightmapType;
use ::horizon_core::nbt::{Compound, JavaString, Tag};
use ::horizon_core::position::ChunkPos;
use ::horizon_core::random::{LegacyRandom, WorldgenRandom};
use ::horizon_world::registry::BlockRegistry;
use ::horizon_world::worldgen::biome::BiomeId;
use ::horizon_world::worldgen::block_feature::FeatureBlockBindings;
use ::horizon_world::worldgen::anchor::WorldGenerationContext;
use ::horizon_world::worldgen::structure::jigsaw::JigsawContext;
use ::horizon_world::worldgen::structure::legacy::LegacyPiece;
use ::horizon_world::worldgen::structure::mod_types::{ModStructureType, mod_structure_types};
use ::horizon_world::worldgen::structure::start::{
    NoiseColumnTarget, Piece, Rings, StartContext, StructureRegistry, StructureStart, create_starts,
};
use ::horizon_world::worldgen::structure::{Rotation, StructureResources};
use ::mod_lithostitched::json::full;
use ::mod_lithostitched::land::At;
use ::mod_lithostitched::placement::Condition;
use ::mod_lithostitched::serde_json::Value;
use ::mod_lithostitched::structures::CONDITIONS;
use ::std::collections::{BTreeMap, BTreeSet};
use ::std::sync::Arc;

use super::fnr_litho_changed::{Changed, Inner};
use super::fnr_litho_engine::{self as engine, Live, lock};
use super::fnr_litho_kinds::{Own, load};
use super::fnr_litho_structures::{Here, again, dimension};

type Outcome<T> = ::core::result::Result<T, String>;

/// One of them, ready to be made.
pub struct Other {
    kind: String,
    beached: bool,
    conditions: Vec<Condition>,
    list: StructureRegistry,
    bindings: FeatureBlockBindings<'static>,
    /// How this mod starts it, where the game can't.
    own: Option<Own>,
    /// Whether its blocks change on their way.
    changes: bool,
}

impl Other {
    pub fn read(live: &Live, id: &str) -> Outcome<Self> {
        let world = &live.made.world;
        let value = world.registries.get("structures").and_then(|all| all.read_only(id)).ok_or("not there")?;
        let conditions = value[CONDITIONS].as_array().into_iter().flatten().map(|one| Condition::read(&*live.maker, one));
        let inside = &value["delegate"];
        let data = lock(&live.data).upgrade().ok_or("no world")?;
        let names = data.biome_names();
        let biomes = |value: &::serde_json::Value| {
            let value = Value::String(value.to_string());
            let value = value.as_str().and_then(|text| ::mod_lithostitched::serde_json::from_str::<Value>(text).ok());
            let all = value.and_then(|value| world.holders("worldgen/biome", &value).ok()).unwrap_or_default();
            let number = |name: &String| names.iter().position(|other| **other == **name);
            Ok(all.iter().filter_map(number).map(|number| BiomeId(number as _)).collect::<BTreeSet<BiomeId>>())
        };
        // A set that has it in every chunk.
        let set = ::serde_json::json!({
            "structures": [{"structure": id, "weight": 1}],
            "placement": {"type": "minecraft:random_spread", "spacing": 1, "separation": 0, "salt": 0},
        });
        let list = StructureRegistry::new(
            &BTreeMap::from([(id.to_owned(), inside.to_string())]),
            &BTreeMap::from([(id.to_owned(), set.to_string())]),
            BTreeMap::new(),
            &biomes,
            mod_structure_types(),
        );
        let mut tags = BTreeMap::new();
        for tag in world.tag_names("block") {
            // The game knows the blocks of every mod; a tag may name one that isn't there.
            let mut blocks = world.tag("block", &tag);
            blocks.retain(|block| live.registry.default_state(block).is_some());
            tags.insert(tag, blocks);
        }
        let kind = full(inside["type"].as_str().unwrap_or_default());
        let own = world.breaks_parity || matches!(kind.as_str(), "minecraft:ruined_portal" | "minecraft:nether_fossil");
        Ok(Self {
            own: if own { Own::read(&kind, inside)? } else { None },
            changes: value["changes"] == true,
            kind,
            beached: inside["is_beached"] == true,
            conditions: conditions.collect::<Outcome<_>>()?,
            list: list.map_err(|error| format!("{error:?}"))?,
            bindings: FeatureBlockBindings::with_tags(live.registry, numbers(live.registry), &tags)
                .map_err(|error| format!("{error:?}"))?,
        })
    }

    /// Its pieces as they were saved, if they were.
    fn again(&self, live: &Arc<Live>, resources: &StructureResources, dimension: &str, chunk: ChunkPos, id: &str) -> Option<Vec<Box<dyn LegacyPiece>>> {
        let (saved, start) = again(live, dimension, chunk, id, self.own.is_none())?;
        let changed =
            |inner| Box::new(Changed::new(live, &self.kind, self.own.is_some(), dimension, inner)) as Box<dyn LegacyPiece>;
        if self.own.is_none() {
            let start = start?;
            return Some((0..start.pieces.len()).map(|number| changed(Inner::Read(start.clone(), number))).collect());
        }
        let Some(Tag::List(pieces)) = saved.get("Children") else { return None };
        let load = |piece: &Tag| match piece {
            Tag::Compound(piece) => Some(changed(Inner::Made(load(live, resources, piece)?))),
            _ => None,
        };
        pieces.iter().map(load).collect()
    }

    /// Where the game says it starts: a condition looks at that place.
    fn at(&self, context: &mut dyn StartContext, start: &StructureStart, mut random: WorldgenRandom<LegacyRandom>, seen: At) -> At {
        let (x, z) = (start.chunk.x * 16, start.chunk.z * 16);
        let first = start.pieces.first();
        let mut middle = |kind| [x + 8, context.base_height(x + 8, z + 8, kind) - 1, z + 8];
        match self.kind.as_str() {
            "minecraft:shipwreck" if self.beached => middle(HeightmapType::WorldSurfaceWg),
            "minecraft:igloo" | "minecraft:swamp_hut" | "minecraft:desert_pyramid" | "minecraft:jungle_temple" => {
                middle(HeightmapType::WorldSurfaceWg)
            }
            "minecraft:buried_treasure" | "minecraft:ocean_monument" | "minecraft:ocean_ruin" | "minecraft:shipwreck" => {
                middle(HeightmapType::OceanFloorWg)
            }
            "minecraft:woodland_mansion" | "minecraft:end_city" => {
                // The lowest corner of a square that goes the way the building does.
                let (x, z) = (x + 7, z + 7);
                let (wide, deep) = match Rotation::random(&mut random) {
                    Rotation::None => (5, 5),
                    Rotation::Clockwise90 => (-5, 5),
                    Rotation::Clockwise180 => (-5, -5),
                    Rotation::Counterclockwise90 => (5, -5),
                };
                let corners = [(x, z), (x, z + deep), (x + wide, z), (x + wide, z + deep)];
                let heights = corners.map(|(x, z)| context.base_height(x, z, HeightmapType::WorldSurfaceWg) - 1);
                [x, heights.into_iter().min().unwrap_or(0), z]
            }
            "minecraft:mineshaft" => [x + 8, first.map_or(50, |piece| piece.bounding_box().min[1]), z],
            "minecraft:stronghold" => [x, 0, z],
            "minecraft:fortress" => [x, 64, z],
            "minecraft:ruined_portal" | "minecraft:nether_fossil" => {
                let saved = first.and_then(|piece| piece.save()).unwrap_or_default();
                let part = |key: &str| match saved.get(&JavaString::from(key)) {
                    Some(Tag::Int(part)) => Some(*part),
                    _ => None,
                };
                match (part("TPX"), part("TPY"), part("TPZ")) {
                    (Some(x), Some(y), Some(z)) => [x, y, z],
                    _ => seen,
                }
            }
            // A kind of another mod: the game only tells which four blocks it looked at.
            _ => seen,
        }
    }
}

/// The properties that are numbers.
fn numbers(registry: &BlockRegistry) -> BTreeSet<(String, String)> {
    let mut found = BTreeSet::new();
    for block in registry.block_names() {
        let Some(state) = registry.default_state(block).and_then(|state| registry.state(state)) else { continue };
        for (name, value) in &state.properties {
            if value.parse::<i32>().is_ok() {
                found.insert((block.to_owned(), name.to_string()));
            }
        }
    }
    found
}

/// The place it's made in, with what the game asked last.
struct Through<'a> {
    inner: &'a mut dyn StartContext,
    seen: At,
}

impl JigsawContext for Through<'_> {
    fn min_y(&self) -> i32 {
        self.inner.min_y()
    }
    fn max_y(&self) -> i32 {
        self.inner.max_y()
    }
    fn base_height(&mut self, x: i32, z: i32, kind: HeightmapType) -> i32 {
        self.inner.base_height(x, z, kind)
    }
    fn column_has_valid_biome(&mut self, x: i32, z: i32, min_y: i32, max_y: i32) -> bool {
        self.inner.column_has_valid_biome(x, z, min_y, max_y)
    }
}

impl StartContext for Through<'_> {
    fn seed(&self) -> i64 {
        self.inner.seed()
    }
    fn sea_level(&self) -> i32 {
        self.inner.sea_level()
    }
    fn alias(&self) -> ::horizon_core::chunk_alias::LevelAlias {
        self.inner.alias()
    }
    fn generator_min_y(&self) -> i32 {
        self.inner.generator_min_y()
    }
    fn base_column(&mut self, x: i32, z: i32, kind: HeightmapType) -> Vec<bool> {
        self.inner.base_column(x, z, kind)
    }
    fn base_columns_by(&mut self, x: i32, z: i32, count: usize, kind: &dyn Fn(usize) -> HeightmapType) -> Vec<Vec<bool>> {
        self.inner.base_columns_by(x, z, count, kind)
    }
    fn noise_column_into(&mut self, x: i32, z: i32, column: &mut dyn NoiseColumnTarget) {
        self.inner.noise_column_into(x, z, column);
    }
    fn cold_enough_to_snow(&mut self, biome: BiomeId, at: At) -> bool {
        self.inner.cold_enough_to_snow(biome, at)
    }
    fn generation(&self) -> WorldGenerationContext {
        self.inner.generation()
    }
    fn noise_biome(&mut self, quart: At) -> BiomeId {
        self.seen = quart.map(|part| part << 2);
        self.inner.noise_biome(quart)
    }
    fn noise_biomes(&mut self, quarts: &[At]) -> Vec<BiomeId> {
        self.inner.noise_biomes(quarts)
    }
    fn set_valid_biomes(&mut self, biomes: Option<&BTreeSet<BiomeId>>) {
        self.inner.set_valid_biomes(biomes);
    }
}

pub struct Standing;

impl ModStructureType for Standing {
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
        let text = |key: &str| match config.get(key) {
            Some(Tag::String(text)) => text.to_string_lossy().to_string(),
            _ => String::new(),
        };
        let live = engine::world(&text("world"))?;
        let id = text("id");
        let other = live.structures_kept.other(&live, &id)?;
        let dimension = dimension(chunk);
        let mut dice = random.clone();
        let (at, pieces) = if let Some(own) = &other.own {
            own.start(&live, context, resources, chunk, &mut dice)?
        } else {
            let mut through = Through { inner: context, seen: [0; 3] };
            let list = (&other.list, &other.bindings);
            let start = create_starts(list.0, resources, list.1, &mut through, &[0], &Rings::new(), chunk).pop()?;
            let seen = through.seen;
            let at = other.at(context, &start, random.clone(), seen);
            let pieces = start.pieces.into_iter().filter_map(|piece| match piece {
                Piece::Legacy(piece) => Some(piece),
                Piece::Pool(_) => None,
            });
            (at, pieces.collect())
        };
        // One that was saved stays as it was.
        if other.changes && let Some(pieces) = other.again(&live, resources, &dimension, chunk, &id) {
            return Some((at, pieces));
        }
        let mut here = Here { context, live: &live, dimension: &dimension };
        if !other.conditions.iter().all(|condition| condition.test(&mut here, at)) {
            return None;
        }
        if !other.changes && other.own.is_none() {
            return Some((at, pieces));
        }
        let own = other.own.is_some();
        let changed = |piece| Box::new(Changed::new(&live, &other.kind, own, &dimension, Inner::Made(piece))) as Box<dyn LegacyPiece>;
        Some((at, pieces.into_iter().map(changed).collect()))
    }
    fn load_piece(&self, _: &BlockRegistry, _: &Compound) -> Option<Box<dyn LegacyPiece>> {
        None
    }
}
