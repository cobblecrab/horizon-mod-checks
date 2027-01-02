//! What the original says about each of its blocks, as `tools/framedblocks/pack.py` wrote it from a real Java game: the
//! properties of every block and, for every state, its shapes, its light, how it turns, its two halves and how its picture is cut.
use std::collections::HashMap;
use std::sync::LazyLock;

use crate::cut::{Dir, Op};

/// A box in a block: least corner, most corner.
pub type Bounds = [f32; 6];

pub struct Tables {
    pub shapes: Vec<Vec<Bounds>>,
    pub pictures: Vec<Picture>,
    /// Every different list of steps, for the tests.
    pub ops: Vec<std::sync::Arc<[Op]>>,
    /// For each of the 42 places a neighbour can ask about (6 sides, each as a whole and at its 6 edges), which half answers.
    pub halves: Vec<[Half; 42]>,
    /// Where the coverings of a paint roller may lie, on the whole block or its first half, and on its second.
    covered: Vec<[Covered; 2]>,
    pub blocks: Vec<Block>,
    /// What there is to choose before putting a block down.
    pub ways: Vec<Way>,
    /// For each side: how wide a row is, and which kind of side (row) is hidden by which kind (bit).
    hiding: [(usize, Vec<u8>); 6],
    by_id: HashMap<&'static str, u16>,
}

/// How the picture of a state is made from the picture of a whole block.
pub struct Picture {
    /// Whole sides are handed over too, instead of being drawn as they are.
    pub all: bool,
    /// A part that isn't cut from the camo belongs to it: a model of its own, extra quads, ...
    pub base: bool,
    pub force_base: bool,
    pub uncached: bool,
    pub solid: bool,
    pub overlay: bool,
    /// The class of the original that draws it.
    pub class: &'static str,
    /// Made for one block that was hammered into shape, not one of the original's own.
    pub bent: bool,
    pub quads: Vec<Cut>,
}

/// One quad: the camo's quads on side `from` go through `ops`.
pub struct Cut {
    pub from: Dir,
    /// Hidden with this side of the block; `None` is never hidden.
    pub cull: Option<Dir>,
    pub facing: Dir,
    pub ops: std::sync::Arc<[Op]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Half {
    None,
    First,
    Second,
    Both,
}

/// What follows from a block's shape, as the running original answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground {
    /// Whether a mob goes through on land, in water and in the air; whether a zombie, an ocelot and a polar bear appear on it; whether
    /// redstone goes through it; whether a zombie may appear inside; `STURDY_TOP`; `isSolid`; `isSolidRender`; whether it gives a signal.
    pub flags: u16,
    /// `WalkNodeEvaluator.getPathTypeFromState`.
    pub path: &'static str,
}

/// As in `tools/framedblocks/pack.py`.
const PATHS: [&str; 9] = ["OPEN", "BLOCKED", "WATER", "FENCE", "RAIL", "TRAPDOOR", "DOOR_OPEN", "DOOR_WOOD_CLOSED", "DOOR_IRON_CLOSED"];

impl Half {
    fn of(value: u8) -> Self {
        match value & 3 {
            0 => Self::None,
            1 => Self::First,
            2 => Self::Second,
            _ => Self::Both,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    Normal,
    Destroy,
    Block,
    Ignore,
    PushOnly,
}

pub struct Way {
    pub property: &'static str,
    /// In the order they come by, with what is said about each.
    pub values: Vec<(&'static str, Vec<Said>)>,
}

/// A line about a chosen state: `label` with `value` in it. Without a dot `value` is just that text.
pub struct Said {
    pub label: &'static str,
    pub value: &'static str,
    pub color: &'static str,
}

/// `StateCycleSpec`: what a player can choose about a block before putting it down.
pub struct Choice {
    /// Where it begins. The properties there is nothing to choose about keep these values.
    pub first: State,
    /// Numbers in [`Tables::ways`], in the order they are told, each with its turn: turn 0 goes round fastest.
    pub ways: Vec<(u16, u16)>,
}

/// A property of a block, with what it can be.
pub struct Property {
    pub name: &'static str,
    pub values: Vec<&'static str>,
    pub default: u8,
}

/// A fact about the states of a block, kept once for the properties it depends on.
struct Field {
    /// For each property of the block, how many values further its next value is (0: it doesn't matter).
    strides: Vec<u16>,
    values: Vec<u16>,
}

pub struct Block {
    pub id: &'static str,
    /// The original's name for what kind of block it is.
    pub kind: &'static str,
    pub properties: Vec<Property>,
    flags: u16,
    /// The block of Minecraft whose rules it follows, and the properties that come with that one.
    pub template: &'static str,
    pub given: Vec<&'static str>,
    pub item: &'static str,
    pub sounds: &'static str,
    pub hardness: f32,
    pub resistance: f32,
    pub friction: f32,
    pub map_color: u8,
    /// The state its item looks like (`getItemModelSource`).
    pub item_state: Option<State>,
    pub choice: Option<Choice>,
    pub instrument: u8,
    facts: u8,
    fields: [Option<Box<Field>>; 32 + 9 * 16],
    /// For each property, how many states further its next value is.
    strides: Vec<u16>,
    pub states: u16,
}

/// A state of a block: its number in the original's own order.
pub type State = u16;

/// What the original's `StateCache` says about coverings.
pub struct Covered {
    /// The sides that can be covered completely where the frame doesn't reach the side of its block, a bit for each.
    pub sides: u8,
    /// Whether a side has the edge of a covering: on a part inside the block, one that stays away from the edge, and one that does both.
    /// Four bits for each side.
    edges: [u32; 3],
}

impl Covered {
    pub fn edge(&self, side: Dir, edge: Dir, inside: bool, short: bool) -> bool {
        let (side, edge) = (side as u32, edge as u32);
        let at = side * 4 + if edge / 2 > side / 2 { edge - 2 } else { edge };
        let kind = match (inside, short) {
            (true, false) => 0,
            (false, _) => 1,
            (true, true) => 2,
        };
        self.edges[kind] >> at & 1 != 0
    }
}

macro_rules! flags {
    ($field:ident $($(#[$doc:meta])* $name:ident $bit:literal)*) => {
        $($(#[$doc])* pub fn $name(&self) -> bool { self.$field & (1 << $bit) != 0 })*
    };
}

impl Block {
    flags! { flags
        waterloggable 0
        /// It can be solid at all, with a solid camo.
        occludes 1
        can_be_intangible 2
        has_item 3
        special_entity 4
        double 5
        special_outline 6
        connected_textures 7
        overlays 8
        /// Applying a camo in a crafting grid takes two.
        two_camos_in_recipe 9
    }
    flags! { facts
        needs_tool 0
        lights_from_lava 1
        /// What the block was made with: `false` for one that never hides a neighbour's side.
        can_occlude 2
        own_item 3
        conducts 4
        conducts_by_state 5
    }

    fn field(&self, field: usize, state: State) -> u16 {
        match &self.fields[field] {
            Some(field) => field.values[self.at(&field.strides, state)],
            None => 0,
        }
    }

    fn at(&self, strides: &[u16], state: State) -> usize {
        let mut at = 0;
        for ((property, own), stride) in self.properties.iter().zip(&self.strides).zip(strides) {
            if *stride != 0 {
                at += usize::from(state / own) % property.values.len() * usize::from(*stride);
            }
        }
        at
    }

    /// The number of the value of property `at`.
    pub fn value(&self, state: State, at: usize) -> u8 {
        (state / self.strides[at] % self.properties[at].values.len() as u16) as u8
    }

    pub fn property(&self, name: &str) -> Option<usize> {
        self.properties.iter().position(|p| p.name == name)
    }

    pub fn get(&self, state: State, name: &str) -> Option<&'static str> {
        let at = self.property(name)?;
        Some(self.properties[at].values[usize::from(self.value(state, at))])
    }

    pub fn is(&self, state: State, name: &str) -> bool {
        self.get(state, name) == Some("true")
    }

    pub fn with_value(&self, state: State, at: usize, value: u8) -> State {
        state - u16::from(self.value(state, at)) * self.strides[at] + u16::from(value) * self.strides[at]
    }

    /// The state with another value; the same state when the block has no such property or value.
    pub fn with(&self, state: State, name: &str, value: &str) -> State {
        let Some(at) = self.property(name) else { return state };
        match self.properties[at].values.iter().position(|v| *v == value) {
            Some(value) => self.with_value(state, at, value as u8),
            None => state,
        }
    }

    pub fn default_state(&self) -> State {
        self.properties.iter().zip(&self.strides).map(|(p, stride)| u16::from(p.default) * stride).sum()
    }

    /// The state with these values; what isn't named is as in the default state.
    pub fn state<'a>(&self, mut value: impl FnMut(&str) -> Option<&'a str>) -> State {
        let mut state = 0;
        for (property, stride) in self.properties.iter().zip(&self.strides) {
            let given = value(property.name).and_then(|v| property.values.iter().position(|own| *own == v));
            state += given.map_or(property.default.into(), |v| v as u16) * stride;
        }
        state
    }

    /// The outline when nothing hides behind it, by its number in [`Tables::shapes`].
    pub fn shape(&self, state: State) -> u16 {
        self.field(0, state)
    }
    pub fn collision(&self, state: State) -> u16 {
        self.field(1, state)
    }
    /// What of the neighbours' sides it hides, and what light it stops.
    pub fn occlusion(&self, state: State) -> u16 {
        self.field(2, state)
    }
    pub fn dampening(&self, state: State) -> u8 {
        self.field(4, state) as u8
    }
    pub fn support(&self, state: State) -> u16 {
        self.field(5, state)
    }
    pub fn visual(&self, state: State) -> u16 {
        self.field(6, state)
    }
    pub fn interaction(&self, state: State) -> u16 {
        self.field(7, state)
    }
    pub fn uses_shape_for_light(&self, state: State) -> bool {
        self.field(3, state) & 2 != 0
    }
    pub fn skylight_passes(&self, state: State) -> bool {
        self.field(3, state) & 4 != 0
    }
    /// Whether a mob can walk, swim and fly through it.
    pub fn passable(&self, state: State) -> [bool; 3] {
        let bits = self.field(3, state) >> 3;
        [bits & 1 != 0, bits & 2 != 0, bits & 4 != 0]
    }
    pub fn ground(&self, state: State) -> Ground {
        let bits = self.field(30, state);
        Ground { flags: bits & 0xFFF, path: PATHS[usize::from(bits >> 12)] }
    }
    pub fn covered<'a>(&self, tables: &'a Tables, state: State, second: bool) -> &'a Covered {
        &tables.covered[usize::from(self.field(31, state))][usize::from(second)]
    }
    pub fn push(&self, state: State) -> Push {
        match self.field(3, state) >> 6 & 7 {
            0 => Push::Normal,
            1 => Push::Destroy,
            2 => Push::Block,
            3 => Push::Ignore,
            _ => Push::PushOnly,
        }
    }
    /// The light it always gives, without its camo.
    pub fn light(&self, state: State) -> u8 {
        (self.field(3, state) >> 9) as u8
    }
    /// The sides its camo fills completely.
    pub fn full_sides(&self, state: State) -> u8 {
        self.field(8, state) as u8
    }
    /// How its camo is drawn: a number in [`Tables::pictures`].
    pub fn picture(&self, state: State) -> Option<u16> {
        self.fields[9].as_ref()?;
        Some(self.field(9, state)).filter(|p| *p != u16::MAX)
    }
    /// The two blocks a double block is made of: number in [`Tables::blocks`], and state.
    pub fn parts(&self, state: State) -> Option<[(u16, State); 2]> {
        self.fields[10].as_ref()?;
        Some([(self.field(10, state), self.field(11, state)), (self.field(12, state), self.field(13, state))])
    }
    /// The half that is on top, for what somebody does to it from above.
    pub fn top(&self, state: State) -> Half {
        Half::of(self.field(14, state) as u8)
    }
    /// The half (or both) that has to be solid for side `side` to be.
    pub fn solidity(&self, state: State, side: Dir) -> Half {
        Half::of((self.field(15, state) >> (2 * side as u16)) as u8)
    }
    /// The half whose camo is seen on `side`, at its edge towards `edge`.
    pub fn camo_half(&self, tables: &Tables, state: State, side: Dir, edge: Option<Dir>) -> Half {
        if self.fields[16].is_none() {
            return Half::First;
        }
        tables.halves[usize::from(self.field(16, state))][side as usize * 7 + edge.map_or(6, |e| e as usize)]
    }
    /// Whether what the block keeps turns with it by the wrench (`shouldNotifyBlockEntityOfWrenchRotation`), for turn 5 to 8: `None`
    /// when the state turned.
    pub fn turns_inside(&self, state: State, turn: usize) -> Option<bool> {
        [None, Some(false), Some(true)][usize::from(self.field(29, state) >> (2 * (turn - 5)) & 3)]
    }
    /// The state after a turn: 0 to 2 for 90, 180 and 270 degrees clockwise, 3 and 4 for the mirrors left-right and front-back, 5 to 8
    /// for the wrench: its first way clockwise and counterclockwise, then its second.
    pub fn turned(&self, state: State, turn: usize) -> State {
        let mut out = state;
        for at in 0..self.properties.len() {
            if self.fields[32 + turn * 16 + at].is_some() {
                out = self.with_value(out, at, self.field(32 + turn * 16 + at, state) as u8);
            }
        }
        out
    }
}

impl Tables {
    pub fn number(&self, id: &str) -> Option<u16> {
        self.by_id.get(id).copied()
    }
    /// Whether the shape of `other`, the neighbour at `side`, covers `own`'s side there. The original's `SideSkipPredicate`s. Only for
    /// blocks with one camo; a double block is asked by its halves.
    pub fn covers(&self, own: (u16, State), other: (u16, State), side: Dir) -> bool {
        let (block, by) = (&self.blocks[usize::from(own.0)], &self.blocks[usize::from(other.0)]);
        let (row, bit) =
            (usize::from(block.field(17 + side as usize, own.1)), usize::from(by.field(23 + side as usize, other.1)));
        let (wide, bits) = &self.hiding[side as usize];
        // Two chains also have to be the same in everything, water and light too.
        bits[row * wide + bit / 8] & (1 << (bit % 8)) != 0 && (block.kind != "framed_chain" || own == other)
    }
    pub fn block(&self, id: &str) -> Option<&Block> {
        self.number(id).map(|n| &self.blocks[usize::from(n)])
    }
}

pub fn tables() -> &'static Tables {
    static TABLES: LazyLock<Tables> = LazyLock::new(|| read(&decode(crate::table::TABLE)));
    &TABLES
}

/// Base64 without padding in the middle, which is all `pack.py` writes.
fn decode(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let text = text.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for four in text.chunks(4) {
        let bits = four.iter().fold(0_u32, |bits, c| bits << 6 | u32::from(value(*c))) << (6 * (4 - four.len()));
        out.extend_from_slice(&bits.to_be_bytes()[1..four.len()]);
    }
    out
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let (head, tail) = self.0.split_first_chunk().expect("table.rs is whole");
        self.0 = tail;
        *head
    }
    fn u8(&mut self) -> u8 {
        self.bytes::<1>()[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.bytes())
    }
    fn f32(&mut self) -> f32 {
        f32::from_le_bytes(self.bytes())
    }
    fn text(&mut self) -> &'static str {
        let len = usize::from(self.u8());
        let (head, tail) = self.0.split_at(len);
        self.0 = tail;
        // Read once and kept as long as the game runs.
        String::from_utf8(head.to_vec()).expect("table.rs has text").leak()
    }
    fn dir(&mut self) -> Option<Dir> {
        Dir::ALL.get(usize::from(self.u8())).copied()
    }
    fn op(&mut self) -> Op {
        match self.u8() {
            0 => Op::Cut { edge: self.dir().expect("a side"), one: self.f32(), two: self.f32() },
            1 => Op::Offset { to: self.dir().expect("a side"), by: self.f32() },
            2 => Op::Position(self.f32()),
            3 => Op::Corners([self.f32(), self.f32(), self.f32(), self.f32()]),
            4 => Op::Rotate {
                axis: self.u8(),
                origin: [self.f32(), self.f32(), self.f32()],
                angle: self.f32(),
                rescale: self.f32() != 0.0,
                scale: [self.f32(), self.f32(), self.f32()],
            },
            5 => Op::Scale { by: self.f32(), origin: [self.f32(), self.f32(), self.f32()] },
            6 => Op::Light { emission: self.u8(), only_more: self.f32() != 0.0 },
            7 => Op::Either,
            other => unreachable!("table.rs has an unknown op {other}"),
        }
    }
}

fn read(bytes: &[u8]) -> Tables {
    let mut r = Reader(bytes);
    assert_eq!(&r.bytes(), b"FBT1");
    let names: Vec<_> = (0..r.u16()).map(|_| r.text()).collect();
    let name = |r: &mut Reader<'_>| names[usize::from(r.u16())];
    let shapes = (0..r.u16())
        .map(|_| (0..r.u8()).map(|_| std::array::from_fn(|_| r.f32())).collect())
        .collect();
    let ops: Vec<std::sync::Arc<[Op]>> = (0..r.u16()).map(|_| (0..r.u8()).map(|_| r.op()).collect()).collect();
    let pictures = (0..r.u16())
        .map(|_| {
            let flags = r.u8();
            let [all, base, force_base, uncached, solid, overlay] = std::array::from_fn(|i| flags & (1 << i) != 0);
            let class = name(&mut r);
            let quads = (0..r.u8())
                .map(|_| Cut {
                    from: r.dir().expect("a side"),
                    cull: r.dir(),
                    facing: r.dir().expect("a side"),
                    ops: ops[usize::from(r.u16())].clone(),
                })
                .collect();
            Picture { all, base, force_base, uncached, solid, overlay, class, bent: false, quads }
        })
        .collect();
    let halves = (0..r.u16()).map(|_| r.bytes::<42>().map(Half::of)).collect();
    let covered = (0..r.u16())
        .map(|_| {
            std::array::from_fn(|_| Covered {
                sides: r.u8(),
                edges: std::array::from_fn(|_| {
                    let [a, b, c] = r.bytes();
                    u32::from_le_bytes([a, b, c, 0])
                }),
            })
        })
        .collect();
    let hiding = std::array::from_fn(|_| {
        let (rows, wide) = (r.u16(), usize::from(r.u16()).div_ceil(8));
        (wide, (0..usize::from(rows) * wide).map(|_| r.u8()).collect())
    });
    let ways = (0..r.u16())
        .map(|_| Way {
            property: name(&mut r),
            values: (0..r.u8())
                .map(|_| {
                    let value = name(&mut r);
                    let said = |r: &mut Reader<'_>| Said {
                        label: name(r),
                        value: name(r),
                        color: ["white", "green", "red"][usize::from(r.u8())],
                    };
                    (value, (0..r.u8()).map(|_| said(&mut r)).collect())
                })
                .collect(),
        })
        .collect();
    let blocks: Vec<_> = (0..r.u16()).map(|_| block(&mut r, &names)).collect();
    assert!(r.0.is_empty(), "table.rs has more than its reader knows");
    let by_id = blocks.iter().enumerate().map(|(at, block)| (block.id, at as u16)).collect();
    Tables { shapes, pictures, ops, halves, covered, blocks, ways, hiding, by_id }
}

fn block(r: &mut Reader<'_>, names: &[&'static str]) -> Block {
    let name = |r: &mut Reader<'_>| names[usize::from(r.u16())];
    let (id, kind) = (name(r), name(r));
    let properties: Vec<_> = (0..r.u8())
        .map(|_| {
            let (name_, default) = (name(r), r.u8());
            Property { name: name_, default, values: (0..r.u8()).map(|_| name(r)).collect() }
        })
        .collect();
    let flags = r.u16();
    let (template, given, item, sounds) = (name(r), name(r), name(r), name(r));
    let (hardness, resistance, friction) = (r.f32(), r.f32(), r.f32());
    let (map_color, instrument, facts) = (r.u8(), r.u8(), r.u8());
    let item_state = Some(r.u16()).filter(|state| *state != u16::MAX);
    let first = r.u16();
    let ways: Vec<_> = (0..r.u8()).map(|_| (r.u16(), r.u16())).collect();
    let choice = (first != u16::MAX).then_some(Choice { first, ways });
    let strides_of = |mask: u16| {
        let mut stride = 1;
        let mut strides = vec![0; properties.len()];
        for (at, property) in properties.iter().enumerate().rev() {
            if mask & (1 << at) != 0 {
                strides[at] = stride;
                stride *= property.values.len() as u16;
            }
        }
        (strides, stride)
    };
    let mut fields = [const { None }; 32 + 9 * 16];
    for _ in 0..r.u8() {
        let key = usize::from(r.u8());
        let (strides, count) = strides_of(r.u16());
        let wide = r.u8() != 0;
        let values = (0..count).map(|_| if wide { r.u16() } else { r.u8().into() }).collect();
        // 0x40 + turn * 16 + property is written so that a reader sees it; here the turns follow the 32 facts.
        fields[if key >= 0x40 { key - 32 } else { key }] = Some(Box::new(Field { strides, values }));
    }
    let (strides, states) = strides_of(u16::MAX);
    let given = given.split_whitespace().collect();
    Block {
        id, kind, properties, flags, template, given, item, sounds, hardness, resistance, friction, map_color, item_state, choice, instrument, facts,
        fields, strides, states,
    }
}

#[cfg(test)]
#[path = "tables_tests.rs"]
mod tests;
