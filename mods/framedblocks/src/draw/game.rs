//! What the drawing asks of Horizon that no hook tells: how every block looks. `src/game/looks.rs` answers it, inside the game.
use crate::cut::Dir;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use mod_api::{BlockKey, BlockMetadata, BlockState};

/// What the light around a block depends on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    /// How bright the corners beside it are.
    pub shade: f32,
    /// The light it gives.
    pub emission: u8,
    pub permeable: bool,
    /// It hides everything behind it.
    pub solid: bool,
    /// It can hide something behind it (`canOcclude`).
    pub occludes: bool,
    /// Drawn as in full light.
    pub emissive: bool,
    /// Something can't get into it anywhere.
    pub full: bool,
    /// One of this mod's blocks.
    pub framed: bool,
    /// How much it shines on a screen that can show more than white (Horizon's own).
    pub tier: u8,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub facing: Dir,
    pub cull: Option<Dir>,
    /// -1: no colour.
    pub tint: i32,
    pub shade: bool,
    /// Shaded as if it faced this way.
    pub shaded_as: Option<Dir>,
    /// The least block and sky light.
    pub light: [u8; 2],
    pub color: Option<u32>,
    pub smooth: Option<bool>,
    /// The number of its texture in Horizon.
    pub sprite: u32,
    pub translucent: bool,
    /// Its texture has no holes where it is used.
    pub opaque: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub smooth: bool,
    pub faces: Vec<Face>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Grass,
    Foliage,
    DryFoliage,
    Water,
    Fixed(u32),
}

/// Blocks go by Horizon's own number for their state here.
pub trait Game: Send + Sync {
    fn number(&self, state: BlockState) -> u32;
    fn state(&self, number: u32) -> BlockState;
    fn facts(&self, state: u32) -> Facts;
    fn metadata(&self) -> &dyn BlockMetadata;
    /// The numbers of the models that `state` has at `pos`, in the order they are drawn.
    fn models(&self, state: u32, pos: [i32; 3], out: &mut Vec<u32>);
    fn model(&self, number: u32) -> Model;
    /// The number of a model the mod asked for by name.
    fn own_model(&self, name: &str) -> Option<u32>;
    /// Whether the game draws side `side` of `own` beside `neighbour`.
    fn shows(&self, own: u32, neighbour: u32, side: Dir) -> bool;
    /// `BlockState.skipRendering`.
    fn skips(&self, own: u32, neighbour: u32, side: Dir) -> bool;
    /// `false`: leaves have no holes.
    fn cutout_leaves(&self) -> bool;
    fn tint(&self, state: u32, index: i32) -> Option<Tint>;
    fn sprite(&self, number: u32) -> Option<&str>;
    /// The texture of a block's crumbs.
    fn particle(&self, state: u32) -> Option<String>;
    /// The number of a texture. Textures that look the same can share one.
    fn sprite_number(&self, name: &str) -> Option<u32>;
}

/// The game as it is now, and how often another one came: resource packs change everything.
static GAME: RwLock<Option<(Arc<dyn Game>, u32)>> = RwLock::new(None);
/// The blocks tagged `framedblocks:non_occludeable`, and the leaves.
static TAGGED: RwLock<Option<[HashSet<BlockKey>; 2]>> = RwLock::new(None);
/// The player's Smooth Lighting.
static SMOOTH: AtomicBool = AtomicBool::new(true);

/// Something looks different from now on, so what is kept of it isn't right any more.
pub fn changed() {
    if let Some((_, count)) = &mut *GAME.write().unwrap_or_else(|e| e.into_inner()) {
        *count += 1;
    }
}

pub fn set_game(game: Arc<dyn Game>) {
    let mut now = GAME.write().unwrap_or_else(|e| e.into_inner());
    let count = now.as_ref().map_or(0, |(_, count)| *count) + 1;
    *now = Some((Arc::new(crate::fluid::Fluids(game)), count));
}

pub fn game() -> Option<(Arc<dyn Game>, u32)> {
    GAME.read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn set_smooth(on: bool) {
    SMOOTH.store(on, Ordering::Relaxed);
}

pub fn smooth() -> bool {
    SMOOTH.load(Ordering::Relaxed)
}

pub fn set_tagged(tagged: [Vec<BlockKey>; 2]) {
    *TAGGED.write().unwrap_or_else(|e| e.into_inner()) = Some(tagged.map(HashSet::from_iter));
}

fn tagged(which: usize, block: BlockKey) -> bool {
    TAGGED.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|tagged| tagged[which].contains(&block))
}

/// Whether a block beside the same block still shows.
pub fn shows_beside_itself(block: BlockKey) -> bool {
    tagged(0, block)
}

pub fn is_leaves(block: BlockKey) -> bool {
    tagged(1, block)
}
