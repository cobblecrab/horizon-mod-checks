// How high the ground is before anything is built on it, for a whole chunk at once: `fnr_litho_heights`. The game's own
// answer for one column costs as much as this does for all 256.
use ::horizon_core::density::Beardifier;
use ::horizon_core::density::graph::DensityCompiler;
use ::horizon_core::density::{DensitySampler, SamplerContext, WorldField, WorldFields};
use ::horizon_core::noise::DensityVolume;
use ::horizon_core::position::ChunkPos;
use ::horizon_core::random::{LegacyRandom, PositionalRandom, RandomSource, XoroshiroRandom};
use ::horizon_world::heightmap::HeightmapType;
use ::horizon_world::registry::{BlockRegistry, BlockStateId};
use ::horizon_world::worldgen::aquifer::{
    AquiferConfig, AquiferField, AquiferSamplers, DisabledAquifer, GlobalFluidPicker, NoiseBasedAquifer,
    RegistryAquiferBlockStates,
};
use ::horizon_world::worldgen::density::DensityRegistry;
use ::horizon_world::worldgen::generator::GenBlockStates;
use ::horizon_world::worldgen::structure::mod_types::mod_structure_types;
use ::horizon_world::worldgen::structure::start::{StructureRegistry, StructureStart, beardifier};
use ::mod_lithostitched::json::full;
use ::mod_lithostitched::serde_json::Value;
use ::std::collections::{BTreeMap, BTreeSet};
use ::std::sync::Arc;

type Outcome<T> = ::core::result::Result<T, String>;

fn failed(error: impl ::core::fmt::Debug) -> String {
    format!("{error:?}")
}

/// The first free block above the highest one of each column, z after z, then x after x.
pub struct Heights {
    /// Above anything that isn't air.
    pub surface: [i32; 256],
    /// Above anything that isn't air or a fluid.
    pub floor: [i32; 256],
    low: i32,
    high: usize,
    /// A bit for every block of the ground, column after column. Caves that are dug later aren't known here.
    solid: Vec<u64>,
}

impl Heights {
    /// What stands at a place of this chunk before anything is put there: ground, water or nothing.
    pub fn bare(&self, [x, y, z]: [i32; 3]) -> &'static str {
        let column = ((z & 15) * 16 + (x & 15)) as usize;
        let number = column * self.high + (y - self.low).max(0) as usize;
        if y < self.low || y >= self.surface[column] {
            "minecraft:air"
        } else if y >= self.floor[column] {
            "minecraft:water"
        } else if self.solid[number / 64] >> (number % 64) & 1 == 1 {
            "minecraft:stone"
        } else {
            "minecraft:air"
        }
    }
}

/// The ground of a flat dimension: one layer after another, from its lowest block.
pub struct Flat {
    states: GenBlockStates,
    air: BlockStateId,
    low: i32,
    height: i32,
    layers: Vec<BlockStateId>,
}

impl Flat {
    pub fn read(
        stem: &Value,
        registry: &BlockRegistry,
        states: GenBlockStates,
        (low, height): (i32, i32),
    ) -> Option<Self> {
        let generator = &stem["generator"];
        if full(generator["type"].as_str()?) != "minecraft:flat" {
            return None;
        }
        let mut layers = Vec::new();
        for layer in generator["settings"]["layers"].as_array()? {
            let state = registry.default_state(&full(layer["block"].as_str()?))?;
            layers.extend(::std::iter::repeat_n(state, layer["height"].as_u64()?.min(4064) as usize));
        }
        Some(Self { states, air: registry.default_state("minecraft:air")?, low, height, layers })
    }

    pub fn state(&self, y: i32) -> BlockStateId {
        let layer = usize::try_from(y - self.low).ok().and_then(|number| self.layers.get(number));
        layer.copied().unwrap_or(self.air)
    }

    /// `FlatLevelSource.getBaseHeight`. It takes the world's highest place for a number of layers, so it never sees those above that.
    pub fn first_free(&self, kind: HeightmapType) -> i32 {
        let most = (self.low + self.height).max(0) as usize;
        let opaque = |state: &BlockStateId| kind.is_opaque(self.states.get(*state));
        self.layers[..most.min(self.layers.len())].iter().rposition(opaque).map_or(self.low, |number| self.low + number as i32 + 1)
    }
}

/// What the ground of one dimension is made from.
pub struct Land {
    registry: &'static BlockRegistry,
    legacy: bool,
    seed: i64,
    low: i32,
    height: i32,
    density: Arc<dyn DensitySampler>,
    aquifer: Option<[Arc<dyn DensitySampler>; 6]>,
    picker: GlobalFluidPicker,
    air: BlockStateId,
    structures: Option<StructureRegistry>,
}

impl Land {
    /// `settings` are the dimension's noise settings, `level` its lowest block and how many there are above it.
    pub fn new(
        settings: &Value,
        (noises, densities): (&BTreeMap<String, String>, &BTreeMap<String, String>),
        structures: &BTreeMap<String, String>,
        registry: &'static BlockRegistry,
        level: (i32, i32),
        seed: i64,
    ) -> Outcome<Self> {
        let legacy = settings["legacy_random_source"].as_bool() == Some(true);
        let mut known = DensityRegistry::from_json(noises, densities).map_err(failed)?;
        let function = settings["noise_router"].get("final_density").ok_or("no final density")?.to_string();
        let function = known.decode_functions(&[&function]).map_err(failed)?[0];
        let config = match settings.get("aquifers").filter(|value| value.is_object()) {
            Some(config) => Some(AquiferConfig::from_json(&config.to_string(), &mut known).map_err(failed)?),
            None => None,
        };
        let mut compiler = DensityCompiler::new_seeded(known.into_graph(), seed, legacy);
        let aquifer = config.map(|config| config.compile(&mut compiler)).transpose().map_err(failed)?;
        let part = |key: &str| settings["noise"][key].as_i64().map(|value| value as i32).ok_or("no noise size");
        let low = part("min_y")?;
        let high = (low + part("height")?).min(level.0 + level.1);
        let low = low.max(level.0);
        let state = |name: &str| registry.default_state(name).ok_or_else(|| format!("no {name}"));
        let air = state("minecraft:air")?;
        let fluid = &settings["default_fluid"];
        let fluid = match fluid.as_str().or_else(|| fluid["id"].as_str()) {
            Some(name) => state(name)?,
            None => state("minecraft:water")?,
        };
        let sea = settings["sea_level"].as_i64().unwrap_or(63) as i32;
        let empty = BTreeMap::new();
        let nowhere = |_: &::serde_json::Value| Ok(BTreeSet::new());
        let structures =
            StructureRegistry::new(structures, &empty, BTreeMap::new(), &nowhere, mod_structure_types());
        if let Err(error) = &structures {
            ::log::warn!("Lithostitched: the ground under structures: {error:?}");
        }
        Ok(Self {
            registry,
            legacy,
            seed,
            low,
            height: high - low,
            density: compiler.get_sampler(function).map_err(failed)?,
            aquifer: aquifer.map(|samplers| AquiferField::ALL.map(|field| samplers.get(field).clone())),
            picker: GlobalFluidPicker::new(sea, fluid, state("minecraft:lava")?, air),
            air,
            structures: structures.ok(),
        })
    }

    /// How the ground makes way for the structures in a chunk.
    pub fn around(&self, starts: &[Arc<StructureStart>], chunk: [i32; 2]) -> Option<Beardifier> {
        let known = self.structures.as_ref().filter(|_| !starts.is_empty())?;
        let named = |start: &Arc<StructureStart>| {
            known.structures.get(start.structure).is_some_and(|found| *found.name == *start.name)
        };
        if !starts.iter().all(named) {
            return None;
        }
        beardifier(known, starts, ChunkPos::new(chunk[0], chunk[1]))
    }

    pub fn heights(&self, chunk: [i32; 2], around: Option<Beardifier>) -> Outcome<Box<Heights>> {
        match self.legacy {
            true => self.with_random(chunk, around, LegacyRandom::new(self.seed)),
            false => self.with_random(chunk, around, XoroshiroRandom::new(self.seed)),
        }
    }

    fn with_random<R: RandomSource>(&self, chunk: [i32; 2], around: Option<Beardifier>, mut random: R) -> Outcome<Box<Heights>>
    where
        R::Positional: PositionalRandom<Source = R>,
    {
        let corner = [chunk[0] * 16, self.low, chunk[1] * 16];
        let volume = DensityVolume::new([16, self.height, 16], corner, [1; 3]).map_err(failed)?;
        let mut context = SamplerContext::cached();
        if let Some(around) = around {
            context = context.with_world_fields(WorldFields::default().with_field(WorldField::Beardifier, Arc::new(around)));
        }
        let high = self.height as usize;
        let mut density = vec![0.0; volume.size()];
        let mut found = Box::new(Heights {
            surface: [self.low; 256],
            floor: [self.low; 256],
            low: self.low,
            high,
            solid: vec![0; (256 * high).div_ceil(64)],
        });
        let mut aquifer = None;
        if let Some(samplers) = &self.aquifer {
            let random = random.fork_positional().from_hash_of("minecraft:aquifer").fork_positional();
            let blocks = RegistryAquiferBlockStates::new(self.registry).map_err(failed)?;
            let samplers = AquiferSamplers::new(samplers.clone());
            let made = NoiseBasedAquifer::new(samplers, self.picker, random, blocks, volume, &mut context);
            aquifer = Some(made.map_err(failed)?);
        }
        let plain = DisabledAquifer::new(self.picker, self.air);
        // Only below this do fluids ask how thin the ground is.
        let limit = aquifer.as_ref().map_or(i32::MIN, |aquifer| aquifer.skip_sampling_above_y());
        context.sample_terrain(&*self.density, &mut density, volume, limit).map_err(failed)?;
        for z in 0..16 {
            for x in 0..16 {
                let column = &density[volume.index([x, 0, z]).ok_or("no column")?..][..high];
                for y in (0..high).filter(|y| column[*y] > 0.0) {
                    let number = (z * 16 + x) * high + y;
                    found.solid[number / 64] |= 1 << (number % 64);
                }
                let ground = column.iter().rposition(|density| *density > 0.0).map_or(0, |number| number + 1);
                let mut floor = self.low + ground as i32;
                let mut surface = floor;
                for y in (ground..high).rev() {
                    let place = [corner[0] + x as i32, self.low + y as i32, corner[2] + z as i32];
                    let density = f64::from(column[y]);
                    let state = match &mut aquifer {
                        Some(aquifer) => aquifer.compute_substance(&mut context, place, density).map_err(failed)?,
                        None => plain.compute_substance(place, density),
                    };
                    if state == Some(self.air) {
                        continue;
                    }
                    surface = surface.max(place[1] + 1);
                    // A wall between two fluids is ground too.
                    if state.is_none() {
                        floor = place[1] + 1;
                        break;
                    }
                }
                found.surface[z * 16 + x] = surface;
                found.floor[z * 16 + x] = floor;
            }
        }
        Ok(found)
    }
}
