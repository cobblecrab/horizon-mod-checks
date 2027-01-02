//! Which frames a player's game has, by section of 16 blocks, so that a section without any costs nothing.
use crate::frame::Frame;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use mod_api::BlockState;

/// A frame as it is drawn.
#[derive(Debug, PartialEq)]
pub struct Look {
    pub frame: Arc<Frame>,
    /// For each half, the colours its kind of camo gives.
    pub tints: [Option<Vec<u32>>; 2],
    /// How slippery its camos are.
    pub slip: [Option<f32>; 2],
    /// For a flower pot, the game's own pot with the same plant.
    pub plant: Option<BlockState>,
}

type Section = HashMap<[i32; 3], Arc<Look>>;

static FRAMES: RwLock<Option<HashMap<[i32; 3], Arc<Section>>>> = RwLock::new(None);

fn section(pos: [i32; 3]) -> [i32; 3] {
    pos.map(|v| v >> 4)
}

impl Look {
    pub fn new(frame: Frame, slip: [Option<f32>; 2], plant: Option<BlockState>) -> Self {
        let tints = [0, 1].map(|half: usize| frame.camos[half].as_ref()?.tints());
        Self { frame: Arc::new(frame), tints, slip, plant }
    }
}

pub fn put(pos: [i32; 3], frame: Frame, slip: [Option<f32>; 2], plant: Option<BlockState>) {
    let look = Arc::new(Look::new(frame, slip, plant));
    let mut frames = FRAMES.write().unwrap_or_else(|e| e.into_inner());
    let section = frames.get_or_insert_default().entry(section(pos)).or_default();
    Arc::make_mut(section).insert(pos, look);
    // That one asks for the frame while it keeps its own list.
    drop(frames);
    super::around::changed(pos);
}

/// The frame at `pos`.
pub fn get(pos: [i32; 3]) -> Option<Arc<Look>> {
    let frames = FRAMES.read().unwrap_or_else(|e| e.into_inner());
    frames.as_ref()?.get(&section(pos))?.get(&pos).cloned()
}

pub fn remove(pos: [i32; 3]) {
    super::around::changed(pos);
    let mut frames = FRAMES.write().unwrap_or_else(|e| e.into_inner());
    let Some(frames) = frames.as_mut() else { return };
    if let Some(known) = frames.get_mut(&section(pos)) {
        Arc::make_mut(known).remove(&pos);
        if known.is_empty() {
            frames.remove(&section(pos));
        }
    }
}

pub fn clear() {
    super::around::clear();
    *FRAMES.write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The frames in the section `at` belongs to and in the ones around it.
pub struct Near {
    middle: [i32; 3],
    sections: [Option<Arc<Section>>; 27],
    /// One that isn't in the world, and hides what is there.
    ghost: Option<([i32; 3], Arc<Look>)>,
}

impl Near {
    /// `None` when the section itself has no frame.
    pub fn new(origin: [i32; 3]) -> Option<Self> {
        let middle = section(origin);
        let frames = FRAMES.read().unwrap_or_else(|e| e.into_inner());
        let frames = frames.as_ref()?;
        frames.get(&middle)?;
        Some(Self::around(middle, Some(frames)))
    }

    fn around(middle: [i32; 3], frames: Option<&HashMap<[i32; 3], Arc<Section>>>) -> Self {
        let sections = std::array::from_fn(|i| {
            let i = i as i32;
            frames?.get(&[middle[0] + i % 3 - 1, middle[1] + i / 9 - 1, middle[2] + i / 3 % 3 - 1]).cloned()
        });
        Self { middle, sections, ghost: None }
    }

    /// For a frame that isn't there.
    pub fn ghost(pos: [i32; 3], look: Arc<Look>) -> Self {
        Self { ghost: Some((pos, look)), ..Self::nothing() }
    }

    /// For something that isn't in a world.
    pub fn nothing() -> Self {
        Self { middle: [0; 3], sections: [const { None }; 27], ghost: None }
    }

    pub fn own(&self) -> impl Iterator<Item = (&[i32; 3], &Arc<Look>)> {
        self.sections[13].iter().flat_map(|section| section.iter())
    }

    pub fn get(&self, pos: [i32; 3]) -> Option<&Arc<Look>> {
        if let Some((_, look)) = self.ghost.as_ref().filter(|(at, _)| *at == pos) {
            return Some(look);
        }
        let at: [i32; 3] = std::array::from_fn(|i| (pos[i] >> 4) - self.middle[i] + 1);
        if at.iter().any(|v| !(0..3).contains(v)) {
            return None;
        }
        self.sections[(at[1] * 9 + at[2] * 3 + at[0]) as usize].as_ref()?.get(&pos)
    }
}
