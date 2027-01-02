// What a tree has to know of each block. Taken from Horizon (https://github.com/horizon-rust/horizon, LGPL-3.0-or-later) at 0342a42, its
// `worldgen/tree_blocks.rs`, so that a tree of ours goes as one of the game's does. Changed: how it's read, and what the
// comments with "Lithostitched" say.
use ::horizon_core::geometry::Direction;
use ::horizon_world::fluid::{FluidKind, FluidState};
use ::horizon_world::registry::BlockStateId;
use ::horizon_world::worldgen::DecodeError;
use ::horizon_world::worldgen::feature::FeatureBlocks;
use ::horizon_world::worldgen::feature_graph::FeatureExecutionError;
use ::mod_lithostitched::land::Blocks;
use ::std::collections::BTreeMap;
use ::std::sync::Arc;

use super::fnr_litho_ground::Shared;

pub const AIR: u32 = 1;
pub const LEAVES: u32 = 1 << 1;
pub const REPLACEABLE_BY_TREES: u32 = 1 << 2;
pub const LOGS: u32 = 1 << 3;
pub const PREVENTS_LEAF_DECAY: u32 = 1 << 4;
pub const VINE: u32 = 1 << 5;
pub const WATER_BLOCK: u32 = 1 << 6;
pub const WATER_SOURCE: u32 = 1 << 7;
pub const WATER_FLUID: u32 = 1 << 8;
pub const REPLACEABLE: u32 = 1 << 9;
pub const SOLID_RENDER: u32 = 1 << 10;
pub const SHELF_MUSHROOM: u32 = 1 << 11;
pub const PERSISTENT: u32 = 1 << 12;
pub const WATERLOGGABLE: u32 = 1 << 13;
pub const FULL_AXIS: u32 = 1 << 17;

/// Immutable per-state facts. Missing tags or blocks are empty classifications.
pub struct TreeBlocks {
    flags: Vec<u32>,
    /// Native LeavesBlock DISTANCE (1..=7) values; 0 when absent.
    distance: Vec<u8>,
    /// Per state, the state with DISTANCE set to 1..=7 (slots 0..7);
    /// `u32::MAX` where the transition does not exist.
    distance_states: Vec<u32>,
    shared: Arc<Shared>,
    defaults: BTreeMap<String, BlockStateId>,
}
impl ::std::fmt::Debug for TreeBlocks {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.debug_struct("TreeBlocks")
            .field("states", &self.flags.len())
            .finish_non_exhaustive()
    }
}
const DEFAULTS: [&str; 7] = [
    "minecraft:vine",
    "minecraft:cocoa",
    "minecraft:bee_nest",
    "minecraft:creaking_heart",
    "minecraft:pale_hanging_moss",
    "minecraft:shelf_mushroom",
    "minecraft:air",
];
const DISTANCE_TEXT: [&str; 8] = ["0", "1", "2", "3", "4", "5", "6", "7"];
impl TreeBlocks {
    // Lithostitched: from this mod's own list of blocks.
    pub fn build(shared: &Arc<Shared>) -> Result<Self, DecodeError> {
        let table = &shared.table;
        let registry = table.registry;
        let kinds = shared.kinds().map_err(DecodeError::Registry)?;
        let mut flags = vec![0u32; registry.len()];
        let mut distance = vec![0u8; registry.len()];
        for index in 0..registry.len() {
            let id = BlockStateId(index as u32);
            let state = index as u32;
            let flag = &mut flags[index];
            for (tag, bit) in [
                ("minecraft:leaves", LEAVES),
                ("minecraft:replaceable_by_trees", REPLACEABLE_BY_TREES),
                ("minecraft:logs", LOGS),
                ("minecraft:prevents_nearby_leaf_decay", PREVENTS_LEAF_DECAY),
            ] {
                if table.tagged(state, tag) {
                    *flag |= bit;
                }
            }
            match table.name(state) {
                "minecraft:vine" => *flag |= VINE,
                "minecraft:water" => *flag |= WATER_BLOCK,
                "minecraft:shelf_mushroom" => *flag |= SHELF_MUSHROOM,
                "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" => *flag |= AIR,
                _ => {}
            }
            let [replaceable, solid_render] = &kinds;
            if replaceable.contains(id) {
                *flag |= REPLACEABLE;
            }
            if solid_render.contains(id) {
                *flag |= SOLID_RENDER;
            }
            if let Some(fluid) = registry.state(id).and_then(|state| FluidState::from_block(state).ok()) {
                match fluid.kind() {
                    FluidKind::Water => *flag |= WATER_SOURCE | WATER_FLUID,
                    FluidKind::FlowingWater => *flag |= WATER_FLUID,
                    _ => {}
                }
            }
            if table.property(state, "persistent") == Some("true") {
                *flag |= PERSISTENT;
            }
            let name = table.name(state);
            if table.values(name, "waterlogged").len() == 2 {
                *flag |= WATERLOGGABLE;
            }
            let values = table.values(name, "axis");
            if values.len() == 3 && ["x", "y", "z"].iter().all(|a| values.iter().any(|v| v == a)) {
                *flag |= FULL_AXIS;
            }
            let values = table.values(name, "distance");
            if values.len() == 7 && (1..=7).all(|n| values.iter().any(|v| *v == n.to_string())) {
                distance[index] = table.property(state, "distance").and_then(|v| v.parse().ok()).unwrap_or(0);
            }
        }
        let mut distance_states = vec![u32::MAX; registry.len() * 7];
        for (index, native) in distance.iter().enumerate() {
            if *native == 0 {
                continue;
            }
            let id = BlockStateId(index as u32);
            for (slot, text) in DISTANCE_TEXT[1..].iter().enumerate() {
                distance_states[index * 7 + slot] = table.with(id.0, "distance", text);
            }
        }
        let defaults = DEFAULTS
            .iter()
            .filter_map(|name| {
                registry
                    .default_state(name)
                    .map(|id| ((*name).to_owned(), id))
            })
            .collect();
        Ok(Self {
            flags,
            distance,
            distance_states,
            shared: shared.clone(),
            defaults,
        })
    }
    pub fn has(&self, state: BlockStateId, flag: u32) -> bool {
        self.flags
            .get(state.0 as usize)
            .is_some_and(|value| value & flag != 0)
    }
    /// Lithostitched: what the game's own features ask for.
    pub fn basics<E>(&self) -> Result<FeatureBlocks, FeatureExecutionError<E>> {
        FeatureBlocks::from_registry(self.shared.table.registry).map_err(|_| FeatureExecutionError::InvalidState)
    }
    pub fn is_air(&self, state: BlockStateId) -> bool {
        self.has(state, AIR)
    }
    /// Whether `state` is one of the registry's states.
    pub fn is_state(&self, state: BlockStateId) -> bool {
        (state.0 as usize) < self.flags.len()
    }
    /// TreeFeature.validTreePos: air or replaceable by trees.
    pub fn valid_tree_pos(&self, state: BlockStateId) -> bool {
        self.has(state, AIR | REPLACEABLE_BY_TREES)
    }
    /// LeavesBlock.getOptionalDistanceAt.
    pub fn leaf_distance(&self, state: BlockStateId) -> Option<i32> {
        if self.has(state, PREVENTS_LEAF_DECAY) {
            return Some(0);
        }
        match self.distance.get(state.0 as usize) {
            Some(0) | None => None,
            Some(d) => Some(i32::from(*d)),
        }
    }
    /// `Block.defaultBlockState`: the block's default state.
    pub fn default_state(&self, name: &str) -> Option<BlockStateId> {
        self.defaults.get(name).copied()
    }
    pub fn with(
        &self,
        state: BlockStateId,
        name: &str,
        value: &str,
    ) -> Option<BlockStateId> {
        // Lithostitched: a state that doesn't have the property says so.
        let table = &self.shared.table;
        table.property(state.0, name)?;
        Some(BlockStateId(table.with(state.0, name, value)))
    }
    /// The state with DISTANCE set to `distance` (1..=7), from the table
    /// built in `build`; states without a table entry fall back to `with`.
    pub fn with_distance(
        &self,
        state: BlockStateId,
        distance: usize,
    ) -> Option<BlockStateId> {
        if let Some(slot) = distance.checked_sub(1)
            && slot < 7
            && let Some(&transition) = self.distance_states.get(state.0 as usize * 7 + slot)
            && transition != u32::MAX
        {
            return Some(BlockStateId(transition));
        }
        self.with(state, "distance", DISTANCE_TEXT.get(distance).copied()?)
    }
    /// BlockState.trySetValue(RotatedPillarBlock.AXIS, axis).
    pub fn try_axis(&self, state: BlockStateId, axis: Axis) -> BlockStateId {
        if self.has(state, FULL_AXIS) {
            self.with(state, "axis", axis.name()).unwrap_or(state)
        } else {
            state
        }
    }
    /// Set WATERLOGGED when the state has that property; otherwise unchanged.
    pub fn waterlogged(&self, state: BlockStateId, value: bool) -> BlockStateId {
        if self.has(state, WATERLOGGABLE) {
            self.with(state, "waterlogged", if value { "true" } else { "false" })
                .unwrap_or(state)
        } else {
            state
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}
impl Axis {
    pub fn name(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
            Self::Z => "z",
        }
    }
    pub fn of(direction: Direction) -> Self {
        match direction {
            Direction::West | Direction::East => Self::X,
            Direction::Down | Direction::Up => Self::Y,
            Direction::North | Direction::South => Self::Z,
        }
    }
}

/// Direction.Plane.HORIZONTAL order.
pub const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];
pub fn clockwise(direction: Direction) -> Direction {
    match direction {
        Direction::North => Direction::East,
        Direction::East => Direction::South,
        Direction::South => Direction::West,
        Direction::West => Direction::North,
        other => other,
    }
}
pub fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}
pub fn decode_direction(name: &str) -> Result<Direction, DecodeError> {
    Direction::ALL
        .into_iter()
        .find(|d| direction_name(*d) == name)
        .ok_or(DecodeError::Field("direction"))
}
pub fn offset(p: [i32; 3], dx: i32, dy: i32, dz: i32) -> [i32; 3] {
    [
        p[0].wrapping_add(dx),
        p[1].wrapping_add(dy),
        p[2].wrapping_add(dz),
    ]
}
pub fn relative(p: [i32; 3], direction: Direction, distance: i32) -> [i32; 3] {
    let n = direction.normal();
    offset(
        p,
        n[0].wrapping_mul(distance),
        n[1].wrapping_mul(distance),
        n[2].wrapping_mul(distance),
    )
}
/// Vec3i.distManhattan, including its float accumulation.
pub fn dist_manhattan(a: [i32; 3], b: [i32; 3]) -> i32 {
    let d = |i: usize| b[i].wrapping_sub(a[i]).wrapping_abs() as f32;
    (d(0) + d(1) + d(2)) as i32
}

/// Java HashSet<BlockPos> with native bucket iteration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JavaPos(pub [i32; 3]);
impl ::horizon_core::java_hash_map::JavaKey for JavaPos {
    fn java_hash(&self) -> i32 {
        let [x, y, z] = self.0;
        y.wrapping_add(z.wrapping_mul(31))
            .wrapping_mul(31)
            .wrapping_add(x)
    }
    fn tie_break(&self, other: &Self) -> ::std::cmp::Ordering {
        // BlockPos is not self-Comparable for HashMap; vanilla falls back to
        // identity hashes, which are not reproducible. Any total order works.
        let key = |p: &Self| (p.0[1], p.0[2], p.0[0]);
        match key(self).cmp(&key(other)) {
            ::std::cmp::Ordering::Equal => ::std::cmp::Ordering::Less,
            ordering => ordering,
        }
    }
}
#[derive(Default)]
pub struct PosSet(::horizon_core::java_hash_map::JavaHashMap<JavaPos, ()>);
impl PosSet {
    pub fn insert(&mut self, p: [i32; 3]) -> bool {
        self.0.put(JavaPos(p), ()).is_none()
    }
    pub fn contains(&self, p: [i32; 3]) -> bool {
        self.0.get(&JavaPos(p)).is_some()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Iteration order of the native set without materializing a position list.
    pub fn iter(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.0.entries().map(|(key, _)| key.0)
    }
    /// Iteration order of the native set.
    pub fn to_vec(&self) -> Vec<[i32; 3]> {
        self.0.entries().map(|(k, _)| k.0).collect()
    }
}

/// Util.shuffle (Fisher-Yates from the end with nextInt(i)).
pub fn shuffle<T>(
    values: &mut [T],
    random: &mut impl ::horizon_core::random::RandomSource,
) -> Result<(), ::horizon_core::random::InvalidBound> {
    for i in (2..=values.len()).rev() {
        let swap = random.next_int_bound(i as i32)? as usize;
        values.swap(i - 1, swap);
    }
    Ok(())
}
