//! With regions on, each group of players far from the others has a thread and a piece of the world of its own. A pump's
//! next block can lie in the piece of another one. Then that thread is asked to take the source, and the pump gets it in its
//! next tick. Without regions nothing of this is used.
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use mod_api::{LevelRef, ServerHost};

use crate::game::{Around, Level};
use crate::pump::{Found, Liquid, Pos, World, takes};

/// How often a thread tries again when the land isn't there yet, one tick after the other.
const TRIES: u32 = 100;

#[derive(Clone, Debug)]
pub struct Errand {
    pub level: LevelRef,
    /// The pump, and the block it's about.
    pub pump: Pos,
    pub at: Pos,
    pub holds: Option<Liquid>,
    pub fits: bool,
    /// The number of the block to put there, as in `Level`.
    pub replacement: Option<usize>,
}

/// A source that was taken, and the block that was put there.
pub type Taken = (Liquid, Option<usize>);

#[derive(Debug)]
enum Stage {
    Asked { errand: Errand, tries: u32 },
    Answered(Option<Taken>),
}

#[derive(Debug)]
struct Open {
    token: u64,
    at: Pos,
    stage: Stage,
}

/// The open errand of each pump. A pump has one at most, and goes on when it's answered.
#[derive(Default)]
struct Errands {
    last: u64,
    open: HashMap<(LevelRef, Pos), Open>,
}

static ERRANDS: Mutex<Option<Errands>> = Mutex::new(None);

fn errands() -> MutexGuard<'static, Option<Errands>> {
    ERRANDS.lock().unwrap_or_else(|e| e.into_inner())
}

fn chunk([x, _, z]: Pos) -> [i32; 2] {
    [x >> 4, z >> 4]
}

fn schedule(host: &mut dyn ServerHost, level: LevelRef, at: Pos, token: u64) -> bool {
    let Some(chunk) = level.chunk_ref(host, chunk(at)) else { return false };
    host.schedule_chunk_task(chunk, 0, token).inspect_err(|error| say!("[{}] {error:?}", crate::MOD_ID)).is_ok()
}

/// Asks whoever has that land. False when nobody can be asked.
pub fn ask(host: &mut dyn ServerHost, errand: Errand) -> bool {
    let (level, pump, at) = (errand.level, errand.pump, errand.at);
    let token = {
        let mut errands = errands();
        let errands = errands.get_or_insert_default();
        errands.last += 1;
        let open = Open { token: errands.last, at, stage: Stage::Asked { errand, tries: 0 } };
        errands.open.insert((level, pump), open);
        errands.last
    };
    let asked = schedule(host, level, at, token);
    if !asked {
        forget(level, pump);
    }
    asked
}

pub enum Answer {
    /// The source, or nothing when there was none for this pump.
    Here(Option<Taken>),
    NotYet,
    /// It never asked for that block.
    Unknown,
}

pub fn answer(level: LevelRef, pump: Pos, at: Option<Pos>) -> Answer {
    let mut errands = errands();
    let Some(errands) = errands.as_mut() else { return Answer::Unknown };
    let of = (level, pump);
    match errands.open.get(&of) {
        None => return Answer::Unknown,
        Some(open) if Some(open.at) != at => {}
        Some(Open { stage: Stage::Asked { .. }, .. }) => return Answer::NotYet,
        Some(_) => {}
    }
    match errands.open.remove(&of) {
        Some(Open { at: asked, stage: Stage::Answered(taken), .. }) if Some(asked) == at => Answer::Here(taken),
        _ => Answer::Unknown,
    }
}

fn forget(level: LevelRef, pump: Pos) {
    if let Some(errands) = errands().as_mut() {
        errands.open.remove(&(level, pump));
    }
}

/// Does the errand `token`, on the thread that has the land.
pub fn run(host: &mut dyn ServerHost, token: u64) {
    let errand = errands().as_ref().and_then(|errands| {
        errands.open.values().find(|open| open.token == token).and_then(|open| match &open.stage {
            Stage::Asked { errand, tries } => Some((errand.clone(), *tries)),
            Stage::Answered(_) => None,
        })
    });
    let Some((errand, tries)) = errand else { return };
    let mut land = Level {
        host,
        level: errand.level,
        pump: errand.pump,
        replacement: errand.replacement,
        took: false,
        tanks: vec![],
        around: Around::default(),
    };
    let found = if errand.level.load_chunk(land.host, chunk(errand.at)) {
        match land.look(errand.at, None, true) {
            Found::Source(liquid) if takes(errand.holds.as_ref(), errand.fits, &liquid) => {
                land.take(errand.at);
                Some((liquid, errand.replacement))
            }
            _ => None,
        }
    } else if tries < TRIES && schedule(land.host, errand.level, errand.at, token) {
        if let Some(open) = errands().as_mut().and_then(|all| all.open.get_mut(&(errand.level, errand.pump))) {
            open.stage = Stage::Asked { errand, tries: tries + 1 };
        }
        return;
    } else {
        None
    };
    if let Some(open) = errands().as_mut().and_then(|all| all.open.get_mut(&(errand.level, errand.pump)))
        && open.token == token
    {
        open.stage = Stage::Answered(found);
    }
}
