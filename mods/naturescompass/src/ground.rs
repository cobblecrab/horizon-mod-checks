//! Asking the game about a world's biomes. Its API can look for a biome in its own way, but can't say which biome comes at a
//! place nobody has been to, or which ones a dimension has. The mixin in `src/mixins/asked.rs` answers that, but only while
//! this mod asks on the same thread.
use mod_api::{LevelRef, ServerHost};
use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError};

/// Where a dimension has which biome.
pub trait Biomes: Send + Sync {
    /// The biome at each place, in steps of four blocks (`getNoiseBiome`).
    fn at(&self, places: &[[i32; 3]]) -> Vec<Option<String>>;
}

#[derive(Clone)]
pub struct Ground {
    pub biomes: Arc<dyn Biomes>,
    /// The lowest and the highest block (`getMinY`, `getMaxY`).
    pub heights: [i32; 2],
}

/// Every dimension with the biomes it can have (`possibleBiomes`).
pub type Dimensions = Arc<Vec<(String, Vec<String>)>>;

/// What each dimension of the open world has. It never changes while the world is open, and looking into a dimension that
/// nobody is in takes a moment.
static KEPT: Mutex<Option<Dimensions>> = Mutex::new(None);

/// For the mixin: what is known already, or else asked of `biomes` for each of `ids`.
pub fn kept_dimensions(ids: Vec<String>, biomes: impl Fn(&str) -> Vec<String>) -> Dimensions {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(kept) = kept.as_ref().filter(|kept| kept.iter().map(|(id, _)| id).eq(&ids)) {
        return kept.clone();
    }
    let all: Dimensions = Arc::new(ids.into_iter().map(|id| (id.clone(), biomes(&id))).collect());
    *kept = Some(all.clone());
    all
}

/// The world closes.
pub fn forget() {
    *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    Ground,
    Dimensions,
    /// What this player may do.
    Rights(u128),
}

/// `PlayerUtils.cheatModeEnabled` and `isOp`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rights {
    pub cheats: bool,
    pub operator: bool,
}

pub enum Answer {
    Ground(Ground),
    Dimensions(Dimensions),
    Rights(Rights),
}

enum Asking {
    Nothing,
    Asked(Question),
    Answered(Answer),
}

thread_local! {
    static ASKING: RefCell<Asking> = const { RefCell::new(Asking::Nothing) };
}

/// What this mod asks with the call that runs now, for the mixin.
pub fn asked() -> Option<Question> {
    ASKING.with_borrow(|asking| match asking {
        Asking::Asked(question) => Some(*question),
        _ => None,
    })
}

pub fn answer(answer: Option<Answer>) {
    ASKING.set(answer.map_or(Asking::Nothing, Asking::Answered));
}

fn ask(host: &dyn ServerHost, level: LevelRef, question: Question) -> Option<Answer> {
    /// Takes the question back whatever happens, so no later call is taken for ours.
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            if asked().is_some() {
                ASKING.set(Asking::Nothing);
            }
        }
    }
    ASKING.set(Asking::Asked(question));
    let back = Back;
    level.sea_level(host);
    drop(back);
    match ASKING.replace(Asking::Nothing) {
        Asking::Answered(answer) => Some(answer),
        _ => None,
    }
}

pub fn ground(host: &dyn ServerHost, level: LevelRef) -> Option<Ground> {
    match ask(host, level, Question::Ground)? {
        Answer::Ground(ground) => Some(ground),
        _ => None,
    }
}

pub fn rights(host: &dyn ServerHost, level: LevelRef, player: u128) -> Rights {
    match ask(host, level, Question::Rights(player)) {
        Some(Answer::Rights(rights)) => rights,
        _ => Rights::default(),
    }
}

/// A question is only asked of a level the game has open, so this is empty when the game changed under the mixin.
pub fn dimensions(host: &dyn ServerHost, level: LevelRef) -> Dimensions {
    match ask(host, level, Question::Dimensions) {
        Some(Answer::Dimensions(dimensions)) => dimensions,
        _ => Dimensions::default(),
    }
}
