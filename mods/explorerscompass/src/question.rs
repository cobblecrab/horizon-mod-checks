//! Asking the game what the mod API doesn't tell: the ground of a dimension, and the world's own lists.
//!
//! The mixin in `src/mixins/asked.rs` answers in place of a read of the API's, but only while [`ask`] is asking on the same
//! thread.
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mod_api::{LevelRef, ServerHost};

use crate::search::Ground;
use crate::structures::Dimension;

/// What never changes while a world is open.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub dimensions: Vec<Dimension>,
    /// The biomes of the tags that were asked for.
    pub tags: HashMap<String, Vec<String>>,
    /// The structures and the sets the game took from the data packs. None when it has no terrain to ask.
    pub structures: Option<HashSet<String>>,
    pub sets: Option<HashSet<String>>,
    /// The sets a superflat Overworld is limited to.
    pub only: Option<HashSet<String>>,
}

/// What can change.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rights {
    /// A singleplayer world that allows commands (`cheatModeEnabled`).
    pub cheats: bool,
    /// The player is on the list of operators, at whatever level (`isOp`).
    pub operator: bool,
}

pub enum Question {
    /// With the biome tags to look up.
    World(Vec<String>),
    /// The ground of the level that is asked, and whether the search needs places in rings.
    Ground(bool),
    /// What the tag `c:hidden_from_locator_selection` holds.
    Hidden,
    /// What this player may.
    Rights(u128),
}

pub enum Answer {
    World(World),
    /// None for a level without structures.
    Ground(Option<Arc<dyn Ground>>),
    Hidden(HashSet<String>),
    Rights(Rights),
}

thread_local! {
    static QUESTION: RefCell<Option<Question>> = const { RefCell::new(None) };
    static ANSWER: RefCell<Option<Answer>> = const { RefCell::new(None) };
}

/// The question that is asked right now. For the mixin.
pub fn asked() -> Option<Question> {
    QUESTION.take()
}

pub fn answer(answer: Answer) {
    ANSWER.set(Some(answer));
}

fn ask(host: &mut dyn ServerHost, level: LevelRef, question: Question) -> Option<Answer> {
    /// Takes the question back even when the read panics, so no other read is taken for ours.
    struct Asking;
    impl Drop for Asking {
        fn drop(&mut self) {
            QUESTION.take();
        }
    }
    ANSWER.take();
    QUESTION.set(Some(question));
    let _asking = Asking;
    level.structures_at(host, [0, 0, 0]);
    ANSWER.take()
}

pub fn world(host: &mut dyn ServerHost, level: LevelRef, tags: Vec<String>) -> Option<World> {
    match ask(host, level, Question::World(tags))? {
        Answer::World(world) => Some(world),
        _ => None,
    }
}

pub fn ground(host: &mut dyn ServerHost, level: LevelRef, rings: bool) -> Option<Arc<dyn Ground>> {
    match ask(host, level, Question::Ground(rings))? {
        Answer::Ground(ground) => ground,
        _ => None,
    }
}

pub fn hidden(host: &mut dyn ServerHost, level: LevelRef) -> HashSet<String> {
    match ask(host, level, Question::Hidden) {
        Some(Answer::Hidden(hidden)) => hidden,
        _ => HashSet::new(),
    }
}

pub fn rights(host: &mut dyn ServerHost, level: LevelRef, player: u128) -> Rights {
    match ask(host, level, Question::Rights(player)) {
        Some(Answer::Rights(rights)) => rights,
        _ => Rights::default(),
    }
}
