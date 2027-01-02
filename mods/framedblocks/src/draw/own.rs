//! What a frame shows beside the block inside it: the flame of a torch, the chains of a sign, the rail on a slope, the edges of a
//! stone button. The list is `own_list.rs`, made from the original's files. The original's `collectAdditionalParts` and
//! `generateOverlayParts`.
use super::own_list;
use crate::cut::{Dir, Op};
use crate::tables::{Block, State, tables};
use std::sync::OnceLock;

use mod_api::{BlockKey, Registrar, StandaloneModelForm};

macro_rules! words {
    ($($(#[$doc:meta])* $name:ident = $bit:literal,)*) => {
        impl Own {
            $($(#[$doc])* pub fn $name(&self) -> bool { self.words & (1 << $bit) != 0 })*
        }
        const WORDS: &[&str] = &[$(stringify!($name)),*];
    };
}
words! {
    /// An empty one looks like its own model.
    base = 0,
    /// An empty one is only its own model, uncut.
    force = 1,
    /// An empty one has a dark filling.
    solid = 2,
    /// Its own model comes along.
    own = 3,
    /// Only what lies on the six sides of its own model comes along.
    sides = 4,
    /// A rail lies on it.
    rail = 5,
    target = 6,
    marked = 7,
    window = 8,
    pot = 9,
    plate = 10,
    button = 11,
    large_button = 12,
    shelf = 13,
}

struct Turned {
    /// The place of a property in the block's list and which of its values this is for.
    when: Vec<(usize, u8)>,
    second: bool,
    /// `NAMES[..]`.
    name: usize,
}

#[derive(Default)]
pub struct Own {
    words: u32,
    models: Vec<Turned>,
}

struct List {
    blocks: Vec<Own>,
    /// The models, each turned one way.
    forms: Vec<StandaloneModelForm>,
}

/// Models that are asked for by name, not turned.
pub const TARGET: &str = "framedblocks:block/target_overlay";
const SLIME: &str = "framedblocks:block/slime_frame";
const REDSTONE: &str = "framedblocks:block/redstone_frame";
/// One quad for each picture of an edge: that is where its texture comes from.
pub const EDGES: &str = "framedblocks:block/edges";
/// So many of its pictures are for stone buttons and plates; the others are for shelves.
pub const MARKED: usize = 9;
/// Only so that its texture is there: `item::windows`.
const DUMMY: &str = "framedblocks:block/camo_applicator_dummy";
/// The pictures of the paint roller's coverings, so that the game has them.
const OVERLAYS: &str = "framedblocks:block/overlays";
pub const MODELS: [&str; 6] = [TARGET, SLIME, REDSTONE, EDGES, DUMMY, OVERLAYS];

/// Blocks of the game whose looks some frames borrow.
struct Borrowed {
    rail: [BlockKey; 4],
    glass: BlockKey,
    dirt: BlockKey,
}

static BORROWED: OnceLock<Borrowed> = OnceLock::new();

pub fn know(registrar: &mut dyn Registrar) {
    let mut key = |id: &str| registrar.block_key(&format!("minecraft:{id}"));
    let rail = ["rail", "powered_rail", "detector_rail", "activator_rail"].map(&mut key);
    let _ = BORROWED.set(Borrowed { rail, glass: key("tinted_glass"), dirt: key("dirt") });
}

pub fn glass() -> Option<BlockKey> {
    Some(BORROWED.get()?.glass)
}

pub fn dirt() -> Option<BlockKey> {
    Some(BORROWED.get()?.dirt)
}

/// The rail that lies on a rail slope.
pub fn rail(block: &Block) -> Option<BlockKey> {
    let at = ["_powered_", "_detector_", "_activator_"].iter().position(|kind| block.id.contains(kind)).map_or(0, |at| at + 1);
    Some(BORROWED.get()?.rail[at])
}

/// The green or red corners.
pub fn marks(block: &Block) -> &'static str {
    if block.id.ends_with("redstone_block") { REDSTONE } else { SLIME }
}

fn list() -> &'static List {
    static LIST: OnceLock<List> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut list = List { blocks: tables().blocks.iter().map(|_| Own::default()).collect(), forms: Vec::new() };
        let mut now = 0;
        for line in own_list::LIST.lines() {
            if line.starts_with("framedblocks:")
                && let Some((id, words)) = line.split_once(": ")
            {
                now = usize::from(tables().number(id).expect("one of the mod's blocks"));
                let bit = |word: &str| 1 << WORDS.iter().position(|known| *known == word).expect("a known word");
                list.blocks[now].words = words.split(' ').map(bit).sum();
                continue;
            }
            let parts: Vec<_> = line.split(' ').collect();
            let [when, model, turns @ .., uvlock] = parts.as_slice() else { panic!("own_list.rs: {line}") };
            let (when, second) = when.strip_prefix("second:").map_or((*when, false), |when| (when, true));
            let turns = std::array::from_fn(|at| turns[at].parse().expect("a number"));
            let block = &tables().blocks[now];
            let when = when.split(',').filter(|part| !part.is_empty()).map(|part| {
                let (name, value) = part.split_once('=').expect("name=value");
                let at = block.property(name).expect("one of the block's properties");
                (at, block.properties[at].values.iter().position(|v| *v == value).expect("one of its values") as u8)
            });
            let when = when.collect();
            let same = |form: &StandaloneModelForm| {
                matches!(form, StandaloneModelForm::Rotated { model: known, turns: by, uvlock: lock, .. }
                    if known == model && *by == turns && *lock == (*uvlock == "1"))
            };
            let name = list.forms.iter().position(same).unwrap_or_else(|| {
                let id = name(list.forms.len());
                list.forms.push(StandaloneModelForm::Rotated { id, model: (*model).to_owned(), turns, uvlock: *uvlock == "1" });
                list.forms.len() - 1
            });
            list.blocks[now].models.push(Turned { when, second, name });
        }
        list
    })
}

fn name(number: usize) -> String {
    format!("framedblocks:own/{number}")
}

pub fn forms() -> Vec<StandaloneModelForm> {
    list().forms.clone()
}

pub fn of(block: u16) -> &'static Own {
    &list().blocks[usize::from(block)]
}

impl Own {
    /// The names of its own models in this state.
    pub fn models(&self, block: &Block, state: State, second: bool) -> impl Iterator<Item = String> {
        let second = second && self.models.iter().any(|model| model.second);
        let shows = move |model: &&Turned| model.second == second && model.when.iter().all(|(at, value)| block.value(state, *at) == *value);
        self.models.iter().filter(shows).map(|model| name(model.name))
    }

    /// Whether edges are drawn over it. Most only once there is a block inside.
    pub fn edged(&self, empty: bool) -> bool {
        self.shelf() || (!empty && (self.plate() || self.button() || self.large_button()))
    }

    /// For edges: the sides whose quads get one. The ones inside the block always do.
    pub fn edge_side(&self, block: &Block, state: State) -> Option<Dir> {
        if self.plate() {
            return Some(Dir::Down);
        }
        if self.shelf() {
            return None;
        }
        Some(button_front(block, state).0.opposite())
    }

    /// The picture for a quad facing `facing`, by its place in the list of edges.
    pub fn edge(&self, block: &Block, state: State, facing: Dir) -> Option<usize> {
        let upright = facing.axis() != 1;
        if self.plate() {
            let kind = ["stone", "obsidian", "gold", "iron"].iter().position(|kind| block.id.contains(kind))?;
            return (!upright).then_some(kind);
        }
        if self.shelf() {
            let chain = ["unconnected", "right", "center", "left"];
            let place = if block.is(state, "powered") { 10 + chain.iter().position(|c| block.get(state, "side_chain") == Some(c))? } else { 9 };
            return upright.then_some(place);
        }
        let (front, wide) = button_front(block, state);
        Some(match (self.large_button(), facing.axis()) {
            (true, axis) => 7 + usize::from(axis != front.axis()),
            (false, axis) if axis == front.axis() => 4,
            (false, axis) => 5 + usize::from(axis == wide),
        })
    }
}

/// Which way a button looks, and the axis whose sides are its long ones.
fn button_front(block: &Block, state: State) -> (Dir, usize) {
    let facing = Dir::ALL.into_iter().find(|dir| Some(dir.name()) == block.get(state, "facing")).unwrap_or(Dir::North);
    let large = block.id.contains("large");
    match block.get(state, "face") {
        // A large one lying down has these two the other way round in the original.
        Some("floor") => (if large { Dir::Down } else { Dir::Up }, facing.axis()),
        Some("ceiling") => (if large { Dir::Up } else { Dir::Down }, facing.axis()),
        _ => (facing, 1),
    }
}

/// What turns the chains of a hanging sign that hangs askew.
pub fn askew(block: &Block, state: State) -> Option<Op> {
    if !block.is(state, "attached") {
        return None;
    }
    let rotation: u8 = block.get(state, "rotation")?.parse().ok()?;
    let angle = f32::from(rotation % 4) * -22.5;
    Some(Op::Rotate { axis: 1, origin: [0.5; 3], angle, rescale: false, scale: [1.0; 3] })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each frame that shows models of its own has some in every state, and only names that are known.
    #[test]
    fn every_state() {
        for (number, block) in tables().blocks.iter().enumerate() {
            let own = of(number as u16);
            if !(own.base() || own.own() || own.sides()) {
                continue;
            }
            for state in 0..block.states {
                assert_ne!(own.models(block, state, false).count(), 0, "{} {state}", block.id);
                for facing in Dir::ALL.into_iter().filter(|_| own.edged(false)) {
                    assert!(own.edge(block, state, facing).is_none_or(|at| at < 14), "{} {state}", block.id);
                }
            }
        }
    }
}
