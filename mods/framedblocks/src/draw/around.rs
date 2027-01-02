//! What a frame does to the shade on the game's own blocks beside it. In the original a frame is as bright as the block inside it
//! (`IFramedBlock.getCamoShadeBrightness`), and Horizon only asks the state, which doesn't know tinted glass from no camo at all. So a
//! frame like that is drawn as the state that is bright, a ghost block of Horizon's: `src/mixins/bright_frames.rs`. Only the drawing sees it.
use super::{game, store};
use crate::camo::Camo;
use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

/// As long as a tick: a frame's state can come later than what is in it, and change without it.
const PAUSE: Duration = Duration::from_millis(50);
/// How many times a changed frame is looked at again.
const LOOKS: u8 = 4;

#[derive(Default)]
struct Frames {
    changed: Vec<([i32; 3], u8)>,
    /// Those that are drawn as another state.
    bright: HashSet<[i32; 3]>,
    looked: Option<Instant>,
}

static FRAMES: Mutex<Option<Frames>> = Mutex::new(None);
/// For every state of a whole frame, the same one that is brighter to what is beside it, and whether that is for what shines (a magma block)
/// or for what light goes through: see `src/game/looks.rs`. 0 for all others.
static BRIGHT: RwLock<Vec<(u32, bool)>> = RwLock::new(Vec::new());

fn frames() -> MutexGuard<'static, Option<Frames>> {
    FRAMES.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_bright(states: Vec<(u32, bool)>) {
    *BRIGHT.write().unwrap_or_else(|e| e.into_inner()) = states;
}

/// The frame at `pos` came, went, or has something else in it.
pub fn changed(pos: [i32; 3]) {
    frames().get_or_insert_default().changed.push((pos, LOOKS));
}

pub fn clear() {
    *frames() = None;
}

/// `state` tells what block is somewhere, and `draw` has another one drawn there, or that one again.
pub fn each(state: impl Fn([i32; 3]) -> u32, mut draw: impl FnMut([i32; 3], Option<u32>)) {
    let mut frames = frames();
    let Some(Frames { changed, bright, looked }) = frames.as_mut() else { return };
    if changed.is_empty() && bright.is_empty() || looked.is_some_and(|last| last.elapsed() < PAUSE) {
        return;
    }
    let Some((game, _)) = game::game() else { return };
    *looked = Some(Instant::now());
    let others = BRIGHT.read().unwrap_or_else(|e| e.into_inner());
    let other = |pos| others.get(state(pos) as usize).copied().filter(|(other, _)| *other != 0);
    changed.retain_mut(|(pos, looks)| {
        let fits = |(_, shines): (u32, bool)| {
            let look = store::get(*pos)?;
            let inside = |camo: &Camo| game.facts(camo.number(&*game));
            look.frame.camos.iter().flatten().map(inside).any(|facts| if shines { facts.emissive } else { facts.shade >= 1.0 }).then_some(())
        };
        if other(*pos).and_then(fits).is_some() {
            bright.insert(*pos);
        } else if bright.remove(pos) {
            draw(*pos, None);
        }
        *looks -= 1;
        *looks > 0
    });
    bright.retain(|pos| {
        let other = other(*pos);
        draw(*pos, other.map(|(other, _)| other));
        other.is_some()
    });
}
