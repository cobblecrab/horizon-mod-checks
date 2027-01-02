//! What the pieces of this mod see of the land that's being made, whoever shows it to them: the game while it makes a
//! chunk, or a test.
use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::Value;

use crate::json::Read;

pub type At = [i32; 3];

/// The game's six sides, in its own order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Side {
    pub const ALL: [Self; 6] = [Self::Down, Self::Up, Self::North, Self::South, Self::West, Self::East];
    /// Around, as the game goes around.
    pub const AROUND: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    pub fn name(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::North => "north",
            Self::South => "south",
            Self::West => "west",
            Self::East => "east",
        }
    }

    pub fn step(self) -> At {
        match self {
            Self::Down => [0, -1, 0],
            Self::Up => [0, 1, 0],
            Self::North => [0, 0, -1],
            Self::South => [0, 0, 1],
            Self::West => [-1, 0, 0],
            Self::East => [1, 0, 0],
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }

    pub fn clockwise(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
            other => other,
        }
    }
}

pub fn moved(at: At, by: At) -> At {
    std::array::from_fn(|axis| at[axis].wrapping_add(by[axis]))
}

pub fn beside(at: At, side: Side) -> At {
    moved(at, side.step())
}

/// The highest block of a column, counted in one of the game's ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    WorldSurfaceWg,
    WorldSurface,
    OceanFloorWg,
    OceanFloor,
    MotionBlocking,
    MotionBlockingNoLeaves,
}

impl Top {
    pub fn read(name: &str) -> Read<Self> {
        Ok(match name {
            "WORLD_SURFACE_WG" => Self::WorldSurfaceWg,
            "WORLD_SURFACE" => Self::WorldSurface,
            "OCEAN_FLOOR_WG" => Self::OceanFloorWg,
            "OCEAN_FLOOR" => Self::OceanFloor,
            "MOTION_BLOCKING" => Self::MotionBlocking,
            "MOTION_BLOCKING_NO_LEAVES" => Self::MotionBlockingNoLeaves,
            _ => return Err(format!("Unknown heightmap {name}")),
        })
    }
}

/// The blocks there are. A state is a block with its properties, under the game's number.
pub trait Blocks {
    fn name(&self, state: u32) -> &str;
    fn property(&self, state: u32, name: &str) -> Option<&str>;
    /// All of them, each with what it is.
    fn properties(&self, state: u32) -> Vec<(String, String)>;
    /// The block's usual state; air for a block that isn't there.
    fn usual(&self, block: &str) -> u32;
    /// The state with one property changed; itself when it has no such property.
    fn with(&self, state: u32, property: &str, value: &str) -> u32;
    /// What a property of a block can be, in the game's order.
    fn values(&self, block: &str, property: &str) -> Vec<String>;
    /// `Block.withPropertiesOf`: the block with what it has in common with the state. A chest's `facing` isn't a barrel's:
    /// the barrel can also face up, and to the game that makes it another property.
    fn like(&self, block: &str, state: u32) -> u32 {
        let from = self.name(state);
        let shared = |name: &str| self.values(from, name) == self.values(block, name);
        let properties = self.properties(state);
        let properties = properties.iter().filter(|(name, _)| shared(name));
        properties.fold(self.usual(block), |new, (name, value)| self.with(new, name, value))
    }
    fn air(&self, state: u32) -> bool;
    fn solid(&self, state: u32) -> bool;
    /// Whether it hides everything behind it.
    fn solid_render(&self, state: u32) -> bool;
    fn tagged(&self, state: u32, tag: &str) -> bool;
}

/// Numbers by chance, in the order in which the game draws them.
pub trait Dice {
    /// From nought up to but not `bound`.
    fn below(&mut self, bound: i32) -> i32;
    fn float(&mut self) -> f32;
    fn double(&mut self) -> f64;
    fn long(&mut self) -> i64;
    /// Any whole number.
    fn int(&mut self) -> i32;
    fn boolean(&mut self) -> bool;
    /// Around nought, most of them close to it.
    fn gaussian(&mut self) -> f64;
}

/// `Mth.randomBetweenInclusive`.
pub fn between(dice: &mut dyn Dice, least: i32, most: i32) -> i32 {
    dice.below(most - least + 1) + least
}

/// `Mth.randomBetween`.
pub fn float_between(dice: &mut dyn Dice, least: f32, most: f32) -> f32 {
    dice.float() * (most - least) + least
}

pub trait Land {
    fn blocks(&self) -> &dyn Blocks;
    fn state(&mut self, at: At) -> u32;
    fn set(&mut self, at: At, state: u32) -> bool;
    /// The same for a place that the original walks along with (`MutableBlockPos`). Only the log shows the difference.
    fn set_walking(&mut self, at: At, state: u32) -> bool {
        self.set(at, state)
    }
    /// Without a look at anything around it.
    fn set_raw(&mut self, at: At, state: u32) {
        self.set(at, state);
    }
    fn can_write(&mut self, at: At) -> bool;
    fn biome(&mut self, at: At) -> String;
    /// The first free block above the highest one.
    fn height(&mut self, top: Top, x: i32, z: i32) -> i32;
    fn seed(&mut self) -> i64;
    fn bottom(&mut self) -> i32;
    /// The highest place a block can be.
    fn top(&mut self) -> i32;
    fn sea_level(&mut self) -> i32 {
        63
    }
    /// Whether something flat holds on to the block on that side.
    fn holds(&mut self, at: At, side: Side) -> bool;
    /// Gives the chest or the suspicious sand here what's in it. False when there's no such thing here.
    fn loot(&mut self, at: At, table: &str, seed: i64) -> bool;
    fn spawner(&mut self, at: At, creature: &str) -> bool;
    /// Lets the block on that side of this one, and this one, see each other: `StructureTemplate.updateShapeAtEdge`.
    fn meet(&mut self, _at: At, _side: Side) {}
    /// Lets a block look at all that's around it: `Block.updateFromNeighbourShapes`.
    fn look_around(&mut self, _at: At) {}
    /// Something that happens to the block (or fluid) of this name a moment after the chunk is there.
    fn later(&mut self, _at: At, _fluid: bool, _name: &str, _delay: i32) {}
    /// Lets a block look around once its chunk and those beside it are there: `ChunkAccess.markPosForPostprocessing`.
    fn mark(&mut self, _at: At) {}
    /// `ServerLevel.scheduleTick` for a block and the fluid in it, without a delay: only a chunk that's done has a clock.
    fn tick(&mut self, _at: At, _state: u32) {}
    /// A number below the bound from the dice that everything in this chunk shares (`WorldGenLevel.getRandom`).
    fn shared_number(&mut self, _near: At, _bound: i32) -> i32 {
        0
    }
    /// The same dice, as yes or no.
    fn shared_coin(&mut self, _near: At) -> bool {
        false
    }
    /// Bees in the nest that is here, each with how long it has been in there.
    fn bees(&mut self, _at: At, _ticks: &[i32]) {}
    /// Whether a structure has a piece in the box between the two corners. `None` asks for any structure.
    fn structure_in(&mut self, structure: Option<&str>, low: At, high: At) -> bool;
}

/// What the generator would make somewhere, also where nothing has been made yet.
pub trait Plan {
    fn biome(&mut self, at: At) -> String;
    fn first_free(&mut self, top: Top, x: i32, z: i32) -> i32;
    /// Whether the land is made of noise. A flat world isn't.
    fn noisy(&self) -> bool;
    /// The value of the density function that `density` names or describes.
    fn density(&mut self, density: &Value, at: At) -> Option<f64>;
    /// The same for a part of the noise router; `None` where the land isn't made of noise.
    fn router(&mut self, target: &str, at: At) -> Option<f64>;
}

pub trait Provider: Send + Sync {
    fn state(&self, land: &mut dyn Land, dice: &mut dyn Dice, at: At) -> u32;
}

pub trait Predicate: Send + Sync {
    fn test(&self, land: &mut dyn Land, at: At) -> bool;
}

pub trait Ints: Send + Sync {
    fn sample(&self, dice: &mut dyn Dice) -> i32;
    fn least(&self) -> i32;
    fn most(&self) -> i32;
}

pub trait Floats: Send + Sync {
    fn sample(&self, dice: &mut dyn Dice) -> f32;
    fn least(&self) -> f32;
    fn most(&self) -> f32;
}

/// Reads the things that the game itself has.
pub trait Maker {
    fn provider(&self, value: &Value) -> Read<Arc<dyn Provider>>;
    fn predicate(&self, value: &Value) -> Read<Arc<dyn Predicate>>;
    fn ints(&self, value: &Value) -> Read<Arc<dyn Ints>>;
    fn floats(&self, value: &Value) -> Read<Arc<dyn Floats>>;
    /// The names of the blocks in a list, or of one block, or of a tag; in the order the game has them.
    fn blocks(&self, value: &Value) -> Read<Arc<Vec<String>>>;
    fn biomes(&self, value: &Value) -> Read<Arc<BTreeSet<String>>>;
    fn is_block(&self, name: &str) -> bool;
    /// Every state of a block, and how the game's files write it.
    fn states(&self, name: &str) -> Vec<(u32, Value)>;
    /// Whether the game can read a block of the ground, and a question about the ground.
    fn state(&self, value: &Value) -> Read<()>;
    fn condition(&self, value: &Value) -> Read<()>;
}

/// The original's own quick sine: a table with steps between its values.
pub fn sine(value: f32) -> f32 {
    table()[((value * 10430.378f32) as i32 & 0xffff) as usize]
}

pub fn cosine(value: f32) -> f32 {
    table()[((value * 10430.378f32 + 16384.0) as i32 & 0xffff) as usize]
}

fn table() -> &'static [f32] {
    static TABLE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| (0..65536).map(|n| (f64::from(n) * std::f64::consts::PI * 2.0 / 65536.0).sin() as f32).collect())
}

#[cfg(test)]
pub mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;
    use crate::json::{field, float, full, int, one_or_more, text};

    /// A few blocks: name, then properties. Its number is its place in the list.
    pub struct Few(Vec<(String, BTreeMap<String, String>)>);

    impl Few {
        fn number(&self, name: &str, properties: &BTreeMap<String, String>) -> Option<u32> {
            self.0.iter().position(|(other, others)| other == name && others == properties).map(|n| n as u32)
        }
    }

    impl Blocks for Few {
        fn name(&self, state: u32) -> &str {
            &self.0[state as usize].0
        }
        fn property(&self, state: u32, name: &str) -> Option<&str> {
            self.0[state as usize].1.get(name).map(String::as_str)
        }
        fn properties(&self, state: u32) -> Vec<(String, String)> {
            self.0[state as usize].1.clone().into_iter().collect()
        }
        fn usual(&self, block: &str) -> u32 {
            self.0.iter().position(|(name, _)| name == block).unwrap_or(0) as u32
        }
        fn with(&self, state: u32, property: &str, value: &str) -> u32 {
            let (name, mut properties) = self.0[state as usize].clone();
            if properties.insert(property.into(), value.into()).is_none() {
                return state;
            }
            self.number(&name, &properties).unwrap_or(state)
        }
        fn values(&self, block: &str, property: &str) -> Vec<String> {
            let mut values = Vec::new();
            for value in self.0.iter().filter(|(name, _)| name == block).filter_map(|(_, all)| all.get(property)) {
                if !values.contains(value) {
                    values.push(value.clone());
                }
            }
            values
        }
        fn air(&self, state: u32) -> bool {
            self.name(state).ends_with("air")
        }
        fn solid(&self, state: u32) -> bool {
            !self.air(state) && !["minecraft:water", "minecraft:lava", "minecraft:vine"].contains(&self.name(state))
        }
        fn solid_render(&self, state: u32) -> bool {
            self.solid(state) && !["minecraft:chest", "minecraft:spawner"].contains(&self.name(state))
        }
        fn tagged(&self, state: u32, tag: &str) -> bool {
            match tag {
                "minecraft:features_cannot_replace" => ["minecraft:chest", "minecraft:bedrock"].contains(&self.name(state)),
                "minecraft:base_stone_overworld" => self.name(state) == "minecraft:stone",
                _ => false,
            }
        }
    }

    /// Land that is `below` under y 64 and air above, and what was put in it.
    pub struct Field {
        pub blocks: Few,
        pub put: BTreeMap<At, u32>,
        pub below: &'static str,
        pub loot: Vec<(At, String, i64)>,
        pub creatures: Vec<(At, String)>,
    }

    impl Field {
        pub fn new(below: &'static str) -> Self {
            let mut few = Vec::new();
            for name in [
                "air", "cave_air", "stone", "dirt", "iron_ore", "gold_ore", "water", "lava", "bedrock", "cobblestone",
                "mossy_cobblestone", "spawner", "sand", "suspicious_sand", "sandstone", "sandstone_slab",
            ] {
                few.push((format!("minecraft:{name}"), BTreeMap::new()));
            }
            for facing in ["north", "east", "south", "west"] {
                few.push(("minecraft:chest".into(), BTreeMap::from([("facing".into(), facing.into())])));
            }
            for bits in 0..32 {
                let sides = ["up", "north", "east", "south", "west"];
                let sides = sides.iter().enumerate().map(|(n, side)| (side.to_string(), (bits >> n & 1 == 1).to_string()));
                few.push(("minecraft:vine".into(), sides.collect()));
            }
            Self { blocks: Few(few), put: BTreeMap::new(), below, loot: Vec::new(), creatures: Vec::new() }
        }
        pub fn number(&self, name: &str) -> u32 {
            self.blocks.usual(&full(name))
        }
        pub fn place(&mut self, at: At, name: &str) {
            let state = self.number(name);
            self.put.insert(at, state);
        }
        pub fn named(&mut self, at: At) -> String {
            let state = self.state(at);
            self.blocks.name(state).trim_start_matches("minecraft:").to_owned()
        }
        pub fn count(&self, name: &str) -> usize {
            self.put.values().filter(|state| self.blocks.name(**state) == full(name)).count()
        }
    }

    impl Land for Field {
        fn blocks(&self) -> &dyn Blocks {
            &self.blocks
        }
        fn state(&mut self, at: At) -> u32 {
            let usual = if at[1] < 64 { self.number(self.below) } else { 0 };
            self.put.get(&at).copied().unwrap_or(usual)
        }
        fn set(&mut self, at: At, state: u32) -> bool {
            self.put.insert(at, state);
            true
        }
        fn can_write(&mut self, _: At) -> bool {
            true
        }
        fn biome(&mut self, at: At) -> String {
            if at[0] < 0 { "a:cold" } else { "a:hot" }.into()
        }
        fn height(&mut self, _: Top, _: i32, _: i32) -> i32 {
            64
        }
        fn seed(&mut self) -> i64 {
            5
        }
        fn bottom(&mut self) -> i32 {
            -64
        }
        fn top(&mut self) -> i32 {
            319
        }
        fn holds(&mut self, at: At, side: Side) -> bool {
            let state = self.state(beside(at, side));
            self.blocks.solid_render(state)
        }
        fn loot(&mut self, at: At, table: &str, seed: i64) -> bool {
            let there = ["chest", "suspicious_sand"].contains(&self.named(at).as_str());
            if there {
                self.loot.push((at, table.into(), seed));
            }
            there
        }
        fn spawner(&mut self, at: At, creature: &str) -> bool {
            self.creatures.push((at, creature.into()));
            self.named(at) == "spawner"
        }
        fn structure_in(&mut self, structure: Option<&str>, low: At, high: At) -> bool {
            structure.is_none_or(|name| name == "a:house") && low[0] <= 0 && high[0] >= 0
        }
    }

    struct One(String);
    impl Provider for One {
        fn state(&self, land: &mut dyn Land, _: &mut dyn Dice, _: At) -> u32 {
            land.blocks().usual(&self.0)
        }
    }
    struct Is(Vec<String>);
    impl Predicate for Is {
        fn test(&self, land: &mut dyn Land, at: At) -> bool {
            let state = land.state(at);
            self.0.iter().any(|name| name == land.blocks().name(state))
        }
    }
    struct Between(i32, i32);
    impl Ints for Between {
        fn sample(&self, dice: &mut dyn Dice) -> i32 {
            if self.0 == self.1 { self.0 } else { between(dice, self.0, self.1) }
        }
        fn least(&self) -> i32 {
            self.0
        }
        fn most(&self) -> i32 {
            self.1
        }
    }
    struct Exactly(f32);
    impl Floats for Exactly {
        fn sample(&self, _: &mut dyn Dice) -> f32 {
            self.0
        }
        fn least(&self) -> f32 {
            self.0
        }
        fn most(&self) -> f32 {
            self.0
        }
    }

    /// Reads just enough for the tests: `{"block": …}`, `{"blocks": …}`, numbers and a range of whole numbers.
    pub struct Simple;
    impl Maker for Simple {
        fn state(&self, value: &Value) -> Read<()> {
            if value == "bad" { Err("bad".into()) } else { Ok(()) }
        }
        fn condition(&self, _: &Value) -> Read<()> {
            Ok(())
        }
        fn provider(&self, value: &Value) -> Read<Arc<dyn Provider>> {
            Ok(Arc::new(One(full(text(value, "block")?))))
        }
        fn predicate(&self, value: &Value) -> Read<Arc<dyn Predicate>> {
            Ok(Arc::new(Is(self.blocks(field(value, "blocks")?)?.to_vec())))
        }
        fn ints(&self, value: &Value) -> Read<Arc<dyn Ints>> {
            Ok(Arc::new(match value {
                Value::Number(_) => Between(int(value)?, int(value)?),
                _ => Between(int(field(value, "min_inclusive")?)?, int(field(value, "max_inclusive")?)?),
            }))
        }
        fn floats(&self, value: &Value) -> Read<Arc<dyn Floats>> {
            Ok(Arc::new(Exactly(float(value)? as f32)))
        }
        fn blocks(&self, value: &Value) -> Read<Arc<Vec<String>>> {
            Ok(Arc::new(one_or_more(value).iter().filter_map(Value::as_str).map(full).collect()))
        }
        fn biomes(&self, value: &Value) -> Read<Arc<BTreeSet<String>>> {
            Ok(Arc::new(one_or_more(value).iter().filter_map(Value::as_str).map(full).collect()))
        }
        fn is_block(&self, _: &str) -> bool {
            true
        }
        fn states(&self, name: &str) -> Vec<(u32, Value)> {
            let few = Field::new("minecraft:stone").blocks;
            (0..few.0.len()).filter(|n| few.0[*n].0 == name).map(|n| (n as u32, json!({"id": name}))).collect()
        }
    }

    #[test]
    fn sides_and_sines() {
        for side in Side::ALL {
            assert_eq!(beside(beside([1, 2, 3], side), side.opposite()), [1, 2, 3]);
        }
        assert_eq!(sine(0.0), 0.0);
        assert!((sine(1.0) - 1f32.sin()).abs() < 1e-3 && (cosine(1.0) - 1f32.cos()).abs() < 1e-3);
        assert!((sine(-1.0) - (-1f32).sin()).abs() < 1e-3);
        assert_eq!(json!(1), 1);
    }
}
