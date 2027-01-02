//! How a frame is drawn: the picture of the block inside it, cut into the frame's shape. The original's `FramedBlockStateModel`,
//! `ClientData` and `CullingHelper`.
use crate::camo::Camo;
use crate::bent::{self, Bent};
use crate::cut::{Dir, Op, Quad};
use crate::fluid;
use crate::frame::Frame;
use crate::overlays;
use crate::settings;
use crate::states;
use crate::tables::{Block, Cut, Half, Picture, State, Tables, tables};
use game::{Face, Facts, Game, Model, Tint};
use light::{Around, Shape, Surroundings};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use store::{Look, Near};

use mod_api::{BlockAndTintGetter, BlockState, ColorResolver, SectionGeometry, SectionGeometryContext, SectionQuad};

mod cover;
pub mod around;
pub mod exact;
pub mod game;
pub mod ghost;
pub mod item;
pub mod light;
pub mod own;
mod own_list;
pub mod store;

/// What an empty frame is made of: the wood, that of a second half, the iron of a reinforced one, and the dark filling.
pub const MODELS: [&str; 4] = [
    "framedblocks:block/framed_cube",
    "framedblocks:block/framed_cube_alt",
    "framedblocks:block/framed_reinforcement",
    "framedblocks:block/framed_underlay",
];

/// One quad of a frame, ready but for its light and colour.
struct Piece {
    face: Face,
    shape: Shape,
    normal: [f32; 3],
    /// Whether its model is lit smoothly.
    smooth: bool,
    /// Whether it is the block inside, and not something of the frame's own.
    camo: bool,
    /// Lies on another quad.
    over: bool,
    /// The block whose colour it has, by its number in the game.
    tint: Option<u32>,
}

/// How far a see-through quad is moved off the one it lies on, in blocks. Horizon draws the two in different ways, and for some
/// places of the camera the lower one won half of the quad.
const OFF: f32 = 1.0 / 4096.0;

impl Piece {
    fn new(face: Face, smooth: bool) -> Self {
        Self { shape: Shape::new(&face.positions, face.facing), normal: light::normal(&face.positions), face, smooth, camo: true, over: false, tint: None }
    }

    fn own(face: Face, smooth: bool) -> Self {
        Self { camo: false, ..Self::new(face, smooth) }
    }
}

/// The quads that are cut are made once for each state of a frame with a certain block in it.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    block: u16,
    state: State,
    second: bool,
    reinforced: bool,
    /// The block inside, by its number in the game; `None`: empty.
    camo: Option<u32>,
    /// The potted plant, by the number of its pot in the game.
    plant: Option<u32>,
    bent: [u8; 6],
    /// The player's setting for the filling of empty frames.
    filled: Option<bool>,
    /// What a paint roller put on it, by its number and that of the whole block's state.
    cover: Option<(u32, (u16, State))>,
}

#[derive(Default)]
struct Made {
    /// Which game (and resource packs) it was made for.
    game: u32,
    cut: HashMap<Key, Arc<[Piece]>>,
    models: HashMap<u32, Arc<[Piece]>>,
    extras: HashMap<u32, Arc<[Piece]>>,
    /// What goes over whole sides: the number of the covering, the sides it covers completely, and the models.
    covers: HashMap<(u32, u8, Box<[u32]>), Arc<[Piece]>>,
}

static MADE: RwLock<Option<Made>> = RwLock::new(None);

fn kept<K: Clone + Eq + std::hash::Hash>(
    game: u32,
    place: fn(&mut Made) -> &mut HashMap<K, Arc<[Piece]>>,
    look: fn(&Made) -> &HashMap<K, Arc<[Piece]>>,
    key: &K,
    make: impl FnOnce() -> Vec<Piece>,
) -> Arc<[Piece]> {
    if let Some(made) = MADE.read().unwrap_or_else(|e| e.into_inner()).as_ref()
        && made.game == game
        && let Some(pieces) = look(made).get(key)
    {
        return pieces.clone();
    }
    let pieces: Arc<[Piece]> = make().into();
    let mut made = MADE.write().unwrap_or_else(|e| e.into_inner());
    let made = made.get_or_insert_default();
    if made.game != game {
        *made = Made { game, ..Made::default() };
    }
    // Another thread may have been first; everybody shows what was there first.
    place(made).entry(key.clone()).or_insert(pieces).clone()
}

/// One quad for the game.
struct Drawn {
    sprite: u32,
    quad: SectionQuad,
}

#[derive(Default)]
struct Bench {
    around: Around,
    numbers: Vec<u32>,
    drawn: Vec<Drawn>,
    exact: Vec<exact::Exact>,
}

thread_local! {
    static BENCH: RefCell<Bench> = RefCell::default();
}

/// Draws every frame of a section.
pub struct Frames;

impl SectionGeometry for Frames {
    fn add(&self, origin: [i32; 3], context: &mut dyn SectionGeometryContext) {
        let Some(near) = Near::new(origin) else { return };
        let Some((game, count)) = game::game() else { return };
        BENCH.with_borrow_mut(|bench| {
            let Bench { around, numbers, drawn, exact } = bench;
            drawn.clear();
            exact.clear();
            {
                let level = context.level();
                let frame = |pos, facts| framed_facts(&*game, &near, pos, facts);
                let mut around = Surroundings { around, game: &*game, level, origin, frame: &frame };
                around.begin();
                let mut work = Work { game: &*game, count, near: &near, level, origin, around, numbers, drawn, exact, item: None, ghost: None, instead: None };
                let mut own: Vec<_> = near.own().collect();
                own.sort_unstable_by_key(|(pos, _)| [pos[1], pos[2], pos[0]]);
                for (pos, look) in own {
                    work.block(*pos, look);
                }
            }
            for Drawn { sprite, quad } in drawn.iter() {
                if let Some(name) = game.sprite(*sprite)
                    && !context.add(name, *quad)
                {
                    exact.clear();
                    break;
                }
            }
            exact::keep(origin, context.level().min_y(), exact);
        });
    }
}

/// What a frame's camo changes about the light around the frame: the original's `getShadeBrightness` and `isEmissiveRendering`.
fn framed_facts(game: &dyn Game, near: &Near, pos: [i32; 3], mut facts: Facts) -> Facts {
    if let Some(look) = near.get(pos) {
        let frame = &look.frame;
        if frame.glowing {
            facts.emission = facts.emission.max(settings::server().glowstone_light);
        }
        for camo in frame.camos.iter().flatten() {
            let inside = game.facts(camo.number(game));
            facts.shade = facts.shade.max(inside.shade);
            facts.emission = facts.emission.max(inside.emission);
            // Not that of a frame with glow paste: in the original that one is only bright itself.
            facts.emissive |= inside.emissive;
        }
    }
    facts
}

struct Work<'a> {
    game: &'a dyn Game,
    count: u32,
    near: &'a Near,
    level: &'a dyn BlockAndTintGetter,
    origin: [i32; 3],
    around: Surroundings<'a>,
    numbers: &'a mut Vec<u32>,
    drawn: &'a mut Vec<Drawn>,
    exact: &'a mut Vec<exact::Exact>,
    /// For an item: every quad with its colour goes here instead.
    item: Option<&'a mut Vec<(Face, u32)>>,
    /// For a frame that isn't there: every quad with its texture goes here instead.
    ghost: Option<&'a mut Vec<(u32, exact::Corners)>>,
    /// The shape to cut instead of the block's own.
    instead: Option<&'static Picture>,
}

/// A frame, or one half of a double one.
#[derive(Clone, Copy)]
struct Part<'a> {
    of: (u16, State),
    /// The block whose shape it shows: mostly itself.
    shown: (u16, State),
    second: bool,
    look: &'a Look,
    /// The camo of this half, and its number in the game.
    camo: Option<(&'a Camo, u32)>,
}

impl Work<'_> {
    fn block(&mut self, pos: [i32; 3], look: &Look) {
        let state = self.level.block_state(pos);
        if let Some(of) = states::of(self.game.metadata(), state) {
            self.framed(pos, state, of, look);
        }
    }

    fn framed(&mut self, pos: [i32; 3], state: BlockState, of: (u16, State), look: &Look) {
        let block = &tables().blocks[usize::from(of.0)];
        let camo = |half: usize| look.frame.camos[half].as_ref().map(|camo| (camo, camo.number(self.game)));
        match block.parts(of.1) {
            Some(parts) if block.double() => {
                for (half, part) in parts.into_iter().enumerate() {
                    self.part(pos, state, of, Part { of: part, shown: part, second: half == 1, look, camo: camo(half) });
                }
            }
            _ => self.part(pos, state, of, Part { of, shown: shown(of), second: false, look, camo: camo(0) }),
        }
    }

    fn part(&mut self, pos: [i32; 3], state: BlockState, outer: (u16, State), part: Part<'_>) {
        let tables = tables();
        let block = &tables.blocks[usize::from(part.shown.0)];
        let fence = self.item.is_some() && block.id == "framedblocks:framed_fence";
        let other = if fence { Some(item::fence()) } else { self.instead };
        // A banner has no picture of its own, only the one that is asked for.
        let Some(picture) = other.or_else(|| Some(&tables.pictures[usize::from(block.picture(part.shown.1)?)])) else { return };
        let extra = own::of(part.shown.0);
        let own = self.game.number(state);
        let at: [i32; 3] = std::array::from_fn(|i| pos[i] - self.origin[i]);
        // The sides that can't be seen: hidden by any block, as the game says, or by another frame.
        let (mut covered, mut hidden) = (0_u8, 0_u8);
        for side in Dir::ALL {
            let by = side.normal();
            let beside = std::array::from_fn(|i| at[i] + by[i]);
            let neighbour = self.around.state(beside);
            if !self.game.shows(own, neighbour, side) {
                covered |= 1 << side as u8;
            } else if self.ghost.is_none() && self.side_hidden(pos, part, outer, side) {
                hidden |= 1 << side as u8;
            }
        }
        hidden |= covered;
        let full = block.full_sides(part.shown.1);
        let empty = part.camo.is_none();
        let reinforced = empty && extra.base() && part.look.frame.reinforced;
        let cover = part.look.frame.overlay.as_ref().and_then(|name| overlays::cover(name));
        let top = cover.as_ref().map_or(0, |cover| cover.top(block, part.shown.1));
        // Whole sides are drawn as the block inside has them at this place.
        if full & !hidden != 0 {
            self.models(pos, part);
            for model in 0..self.numbers.len() {
                self.whole(at, pos, part, own, self.numbers[model], full & !hidden);
            }
            if let Some(cover) = &cover {
                let game = self.game;
                let key = (cover.number, top, self.numbers.as_slice().into());
                let pieces = kept(self.count, |m| &mut m.covers, |m| &m.covers, &key, || {
                    let whole: Vec<Piece> = key.2.iter().flat_map(|number| sides(&game.model(*number))).collect();
                    cover::over(&whole, cover, top, None)
                });
                for piece in pieces.iter() {
                    if piece.face.cull.is_some_and(|side| full & !hidden & 1 << side as u8 != 0) {
                        self.quad(at, pos, part, own, piece);
                    }
                }
            }
        }
        if !(empty && extra.force()) {
            let bent = bent::of(&part.look.frame.special, part.of, part.second);
            let key = Key {
                block: part.shown.0,
                state: part.shown.1,
                second: part.second,
                reinforced: part.look.frame.reinforced,
                camo: part.camo.map(|(_, number)| number),
                bent: match bent {
                    Some(Bent::Corners { by: [a, b, c, d], .. }) => [a, b, c, d, 0, 0],
                    Some(Bent::Sides { by }) => by,
                    // No side can be pushed in this far.
                    None if other.is_some() => [u8::MAX; 6],
                    None => [0; 6],
                },
                filled: settings::client().solid_frames.filter(|_| empty),
                cover: cover.as_ref().map(|cover| (cover.number, outer)),
                plant: part.look.plant.as_ref().filter(|_| extra.pot()).map(|pot| self.game.number(*pot)),
            };
            let pieces = kept(self.count, |m| &mut m.cut, |m| &m.cut, &key, || {
                self.models(pos, part);
                if reinforced {
                    self.numbers.extend(self.game.own_model(MODELS[2]));
                }
                let mut pieces = Vec::new();
                let own = bent.map(|bent| bent::picture(bent, block, part.shown.1, picture));
                let picture = own.as_ref().unwrap_or(picture);
                // Where each layer ends, for the edges.
                let mut ends = Vec::new();
                for number in &*self.numbers {
                    cut(&self.game.model(*number), picture, full, &mut pieces);
                    ends.push(pieces.len());
                }
                if let Some(cover) = &cover {
                    let covered = tables.blocks[usize::from(outer.0)].covered(tables, outer.1, part.second);
                    pieces.extend(cover::over(&pieces, cover, top, Some(covered)));
                }
                self.extra_cut(part, extra, key.plant, &mut pieces);
                self.edges(part, extra, &ends, &mut pieces);
                pieces
            });
            for piece in pieces.iter() {
                if piece.face.cull.is_none_or(|side| hidden & 1 << side as u8 == 0) {
                    self.quad(at, pos, part, own, piece);
                }
            }
        }
        self.extra(at, pos, part, own, extra, covered, hidden);
        if reinforced && full & !hidden != 0
            && let Some(number) = self.game.own_model(MODELS[2])
        {
            self.whole(at, pos, part, own, number, full & !hidden);
        }
    }

    /// Draws the sides `which` of a model.
    fn whole(&mut self, at: [i32; 3], pos: [i32; 3], part: Part<'_>, own: u32, number: u32, which: u8) {
        let game = self.game;
        let pieces = kept(self.count, |m| &mut m.models, |m| &m.models, &number, || sides(&game.model(number)));
        for piece in pieces.iter() {
            if piece.face.cull.is_some_and(|side| which & 1 << side as u8 != 0) {
                self.quad(at, pos, part, own, piece);
            }
        }
    }

    /// The models of what `part` shows, by number.
    fn models(&mut self, pos: [i32; 3], part: Part<'_>) {
        self.numbers.clear();
        let extra = own::of(part.shown.0);
        match part.camo {
            Some((_, number)) => self.game.models(number, pos, self.numbers),
            None if extra.base() => self.own_models(part, extra),
            None => {
                let [plain, second, reinforcement, filling] = MODELS;
                if settings::client().solid_frames.unwrap_or(extra.solid() || self.instead.is_some_and(|other| other.class == "FramedBannerFlagGeometry")) {
                    self.numbers.extend(self.game.own_model(filling));
                }
                self.numbers.extend(self.game.own_model(if part.second { second } else { plain }));
                if part.look.frame.reinforced {
                    self.numbers.extend(self.game.own_model(reinforcement));
                }
            }
        }
    }

    /// Adds the frame's own models, by number.
    fn own_models(&mut self, part: Part<'_>, extra: &own::Own) {
        let block = &tables().blocks[usize::from(part.shown.0)];
        for name in extra.models(block, part.shown.1, part.second) {
            self.numbers.extend(self.game.own_model(&name));
        }
    }

    /// What comes with the cut quads: `collectAdditionalPartsCached`.
    fn extra_cut(&mut self, part: Part<'_>, extra: &own::Own, plant: Option<u32>, pieces: &mut Vec<Piece>) {
        let game = self.game;
        let block = &tables().blocks[usize::from(part.shown.0)];
        let state = part.shown.1;
        if extra.own() {
            let left_out = match () {
                () if block.id.ends_with("item_frame") => !block.is(state, "leather"),
                () if block.id.ends_with("chest") => block.get(state, "state") != Some("closed") || block.get(state, "latch") != Some("default"),
                () => false,
            };
            if left_out {
                return;
            }
            let turn = if block.id.ends_with("hanging_sign") { own::askew(block, state) } else { None };
            // The plate of a lever is cut from the block inside.
            let plate = if block.id.ends_with("lever") { game.sprite_number("framedblocks:block/white") } else { None };
            self.numbers.clear();
            self.own_models(part, extra);
            for number in &*self.numbers {
                let model = game.model(*number);
                for mut face in model.faces {
                    if plate == Some(face.sprite) {
                        continue;
                    }
                    if let Some(turn) = turn {
                        let mut quad = Quad::new(face.positions, face.uvs, face.facing, 0);
                        quad.apply(&[turn]);
                        face.positions = quad.positions;
                    }
                    if block.id.ends_with("glowing_item_frame") {
                        face.light = [5; 2];
                    }
                    pieces.push(Piece::own(face, model.smooth));
                }
            }
        }
        if extra.window()
            && let Some(side) = Dir::ALL.into_iter().find(|side| block.get(state, "face") == Some(side.name()))
            && let Some(glass) = own::glass().and_then(|glass| self.default(glass))
        {
            self.add(glass, |face| (face.cull == Some(side)).then_some(face), pieces);
        }
        if extra.pot() {
            if let Some(plant) = plant {
                let pot = ["minecraft:block/flower_pot", "minecraft:block/dirt"].map(|name| game.sprite_number(name));
                self.add(plant, |face| (!pot.contains(&Some(face.sprite))).then_some(face), pieces);
            }
            if let Some(dirt) = own::dirt().and_then(|dirt| self.default(dirt)) {
                let hides = part.camo.is_some_and(|(_, number)| game.facts(number).occludes);
                let earth = |face: Face| {
                    let side = face.cull.filter(|side| *side == Dir::Up || !hides)?;
                    let ops = match side {
                        Dir::Up => square(6.0, 6.0, 10.0, 10.0, 4.0),
                        Dir::Down => square(6.0, 6.0, 10.0, 10.0, 15.0),
                        _ => upright(6.0, 1.0, 10.0, 4.0, side, 10.0),
                    };
                    let mut quad = Quad::new(face.positions, face.uvs, face.facing, face.light[0]);
                    quad.apply(&ops).then_some(Face { positions: quad.positions, uvs: quad.uvs, ..face })
                };
                self.add(dirt, earth, pieces);
            }
        }
    }

    fn default(&self, block: mod_api::BlockKey) -> Option<u32> {
        BlockState::of(self.game.metadata(), block, &[]).ok().map(|state| self.game.number(state))
    }

    /// Adds the quads of a block of the game.
    fn add(&mut self, number: u32, pick: impl Fn(Face) -> Option<Face>, pieces: &mut Vec<Piece>) {
        self.game.models(number, [0; 3], self.numbers);
        for number in &*self.numbers {
            let model = self.game.model(*number);
            let faces = model.faces.into_iter().filter_map(&pick);
            pieces.extend(faces.map(|face| Piece::own(face, model.smooth)));
        }
    }

    /// The edges of a stone button and its like: the picture of an edge laid over every quad there is, and once more for each layer that has the
    /// same quad: an empty shelf is dark twice. `OverlayQuadGenerator`.
    fn edges(&self, part: Part<'_>, extra: &own::Own, ends: &[usize], pieces: &mut Vec<Piece>) {
        if pieces.is_empty() || !extra.edged(part.camo.is_none()) {
            return;
        }
        let block = &tables().blocks[usize::from(part.shown.0)];
        let state = part.shown.1;
        let Some(pictures) = self.game.own_model(own::EDGES).map(|number| self.game.model(number).faces) else { return };
        let translucent = pieces.iter().any(|piece| piece.face.translucent);
        let side = extra.edge_side(block, state);
        let mut over: Vec<Piece> = Vec::new();
        // Which layer it lies on, and where the edges of that layer begin.
        let (mut layer, mut from) = (0, 0);
        for (at, piece) in pieces.iter().enumerate().filter(|(_, piece)| piece.face.cull.is_none_or(|cull| Some(cull) == side)) {
            let lies = ends.partition_point(|end| *end <= at);
            if lies != layer {
                (layer, from) = (lies, over.len());
            }
            let face = &piece.face;
            let Some(picture) = extra.edge(block, state, face.facing).filter(|at| *at >= own::MARKED || settings::marked_edges()).and_then(|at| pictures.get(at)) else { continue };
            if over[from..].iter().any(|known| known.face.positions == face.positions && known.face.facing == face.facing) {
                continue;
            }
            let uvs = flat_uvs(face.facing, &face.positions);
            let mut face = Face { positions: face.positions, uvs, facing: face.facing, cull: face.cull, ..picture.clone() };
            // The pictures of a shelf are always drawn that way.
            face.translucent |= translucent || extra.shelf();
            over.push(Piece { over: true, ..Piece::own(face, true) });
        }
        pieces.append(&mut over);
    }

    /// What is drawn after everything else: `collectAdditionalPartsUncached`.
    #[expect(clippy::too_many_arguments, reason = "all of one block")]
    fn extra(&mut self, at: [i32; 3], pos: [i32; 3], part: Part<'_>, own: u32, extra: &own::Own, covered: u8, hidden: u8) {
        let block = &tables().blocks[usize::from(part.shown.0)];
        let full = block.full_sides(part.shown.1);
        self.numbers.clear();
        // Which quads: the ones inside the block too, and which sides not.
        let (inside, not) = if extra.sides() {
            self.own_models(part, extra);
            (false, covered)
        } else if extra.rail() {
            let rail = own::rail(block).and_then(|rail| {
                let mut state = BlockState::of(self.game.metadata(), rail, &[]).ok()?;
                for name in ["shape", "powered"] {
                    if let Some(value) = block.get(part.shown.1, name) {
                        state = state.with(self.game.metadata(), name, value).ok()?;
                    }
                }
                Some(self.game.number(state))
            });
            if let Some(rail) = rail {
                self.game.models(rail, pos, self.numbers);
            }
            (true, covered)
        } else if extra.target() {
            self.numbers.extend(self.game.own_model(own::TARGET));
            (false, hidden | !full)
        } else if extra.marked() && part.camo.is_some() && settings::marked_cubes() {
            self.numbers.extend(self.game.own_model(own::marks(block)));
            (false, hidden | !full)
        } else {
            return;
        };
        for model in 0..self.numbers.len() {
            let number = self.numbers[model];
            let game = self.game;
            let pieces = kept(self.count, |m| &mut m.extras, |m| &m.extras, &number, || {
                let model = game.model(number);
                model.faces.into_iter().map(|face| Piece::own(face, model.smooth)).collect()
            });
            for piece in pieces.iter() {
                if piece.face.cull.map_or(inside, |side| not & 1 << side as u8 == 0) {
                    self.quad(at, pos, part, own, piece);
                }
            }
        }
    }

    /// `CullingHelper.isSideHidden`.
    fn side_hidden(&self, pos: [i32; 3], part: Part<'_>, outer: (u16, State), side: Dir) -> bool {
        let by = side.normal();
        let beside = std::array::from_fn(|i| pos[i] + by[i]);
        let state = self.level.block_state(beside);
        let tables = tables();
        let whole = tables.blocks[usize::from(part.of.0)].full_sides(part.of.1) & 1 << side as u8 != 0;
        let Some(other) = states::of(self.game.metadata(), state) else {
            let number = self.game.number(state);
            // A solid neighbour hides it already.
            return whole
                && !self.game.facts(number).solid
                && part_camo(part.look, tables, outer, side, None)
                    .is_some_and(|camo| self.occluded(camo.number(self.game), number, side));
        };
        let Some(look) = self.near.get(beside) else { return false };
        let by = &tables.blocks[usize::from(other.0)];
        if look.frame.is_passed(by) && !part.look.frame.is_passed(&tables.blocks[usize::from(outer.0)]) {
            return false;
        }
        let back = side.opposite();
        if whole || !settings::client().detailed_culling {
            return whole
                && by.full_sides(other.1) & 1 << back as u8 != 0
                && part_camo(part.look, tables, outer, side, None)
                    .zip(part_camo(look, tables, other, back, None))
                    .is_some_and(|(own, by)| self.occluded(own.number(self.game), by.number(self.game), side));
        }
        let own = bent::of(&part.look.frame.special, part.of, part.second);
        let covers = |other, second| {
            tables.covers(part.of, other, side)
                || bent::covers((part.of, own), (other, bent::of(&look.frame.special, other, second)), side)
        };
        let half = match by.parts(other.1).filter(|_| by.double()) {
            Some([first, _]) if covers(first, false) => 0,
            Some([_, second]) if covers(second, true) => 1,
            None if covers(other, false) => 0,
            _ => return false,
        };
        part.camo
            .zip(look.frame.camos[half].as_ref())
            .is_some_and(|((_, own), by)| self.occluded(own, by.number(self.game), side))
    }

    /// `BlockCamoContent.isOccludedBy`: whether nothing of `own` can be seen through `by`.
    fn occluded(&self, own: u32, by: u32, side: Dir) -> bool {
        if self.game.facts(by).solid {
            return true;
        }
        if let Some(hidden) = fluid::hides(own, by) {
            return hidden;
        }
        let block = self.game.state(own).block();
        if block == self.game.state(by).block() { !game::shows_beside_itself(block) } else { self.game.skips(own, by, side) }
    }

    /// Lights and colours one quad and adds it.
    fn quad(&mut self, at: [i32; 3], pos: [i32; 3], part: Part<'_>, own: u32, piece: &Piece) {
        let face = &piece.face;
        if self.item.is_some() {
            let color = 0xFF00_0000 | self.tint(pos, part, piece);
            if let Some(faces) = &mut self.item {
                faces.push((face.clone(), color));
            }
            return;
        }
        let frame = &part.look.frame;
        let camo = part.camo.map(|(_, number)| self.game.facts(number)).unwrap_or_default();
        let facts = framed_facts(self.game, self.near, pos, self.game.facts(own));
        // `Geometry.computeDefaultAmbientOcclusion`, and what the game makes of it.
        let smooth = game::smooth()
            && !frame.emissive
            && camo.emission == 0
            && !camo.emissive
            && piece.smooth
            && face.smooth != Some(false)
            && (settings::client().smooth_when_glowing || facts.emission == 0);
        let toward = |facing: Dir| match (face.shade && !frame.emissive, face.shaded_as) {
            (true, None) => shade(self.level, facing),
            (true, Some(side)) => shade(self.level, side),
            (false, _) => 1.0,
        };
        let (gray, coords) = if smooth && piece.shape.flat() {
            let (brightness, coords) = self.around.smooth(at, face.facing, facts.full, &piece.shape, &face.positions);
            (brightness.map(|b| light::scale(light::gray(b), toward(face.facing))), coords)
        } else if smooth {
            let (brightness, coords) = self.around.slanted(at, facts, piece.normal, &face.positions, toward);
            (brightness.map(light::gray), coords)
        } else {
            let bright = if piece.shape.flat() {
                toward(face.facing)
            } else {
                let parts = (0..3).filter(|axis| piece.normal[*axis] != 0.0);
                parts.map(|axis| toward(Dir::on_axis(axis, piece.normal[axis] > 0.0)) * piece.normal[axis].powi(2)).sum::<f32>().min(1.0)
            };
            ([light::gray(bright); 4], [self.around.flat(facts, at, face.facing, face.cull, &piece.shape); 4])
        };
        let least = if frame.emissive || (camo.emissive && piece.camo) { [15, 15] } else { face.light };
        let coords = coords.map(|c| light::at_least(c, least));
        let tint = self.tint(pos, part, piece);
        let channel = |gray: i32, shift: u32| gray as u32 * (tint >> shift & 255) / 255;
        let colors = gray.map(|g| channel(g, 16) << 16 | channel(g, 8) << 8 | channel(g, 0));
        let off = if piece.over && face.translucent { OFF } else { 0.0 };
        let corners = exact::Corners {
            positions: std::array::from_fn(|i| std::array::from_fn(|axis| face.positions[i][axis] + piece.normal[axis] * off + at[axis] as f32)),
            uvs: face.uvs,
            colors,
            coords,
            facing: face.facing,
        };
        if let Some(ghost) = &mut self.ghost {
            ghost.push((face.sprite, corners));
            return;
        }
        let shine = if piece.camo { exact::Shine { tier: camo.tier, level: camo.emission } } else { exact::Shine::default() };
        // Leaves have no holes with the player's Cutout Leaves off.
        let filled = piece.camo && part.camo.is_some_and(|(camo, _)| !self.game.cutout_leaves() && game::is_leaves(camo.state.block()));
        let pass = exact::Pass { translucent: face.translucent && !filled, filled: face.opaque || filled };
        exact::add(&corners, face.sprite, shine, pass, self.exact, |quad| {
            self.drawn.push(Drawn { sprite: face.sprite, quad });
        });
    }

    /// The colour a quad's texture is multiplied by.
    fn tint(&self, pos: [i32; 3], part: Part<'_>, piece: &Piece) -> u32 {
        const WHITE: u32 = 0xFF_FFFF;
        let face = &piece.face;
        let of_block = |number, index| {
            self.game.tint(number, index).map(|tint| {
                let resolver = match tint {
                    Tint::Grass => ColorResolver::Grass,
                    Tint::Foliage => ColorResolver::Foliage,
                    Tint::DryFoliage => ColorResolver::DryFoliage,
                    Tint::Water => ColorResolver::Water,
                    Tint::Fixed(color) => return color,
                };
                self.level.block_tint(pos, resolver)
            })
        };
        let tint = match part.camo.filter(|_| piece.camo) {
            _ if piece.over && piece.tint.is_some() => piece.tint.and_then(|number| of_block(number, 0)),
            Some((_, number)) if face.tint >= 0 => match &part.look.tints[usize::from(part.second)] {
                Some(colors) => colors.get(face.tint as usize).copied(),
                None => of_block(number, face.tint),
            },
            _ if face.tint >= 0 && own::of(part.shown.0).target() => Some(part.look.frame.ring_color()),
            _ => None,
        };
        let tint = tint.unwrap_or(WHITE) & WHITE;
        match face.color {
            Some(color) => {
                let channel = |shift: u32| (tint >> shift & 255) * (color >> shift & 255) / 255;
                channel(16) << 16 | channel(8) << 8 | channel(0)
            }
            None => tint,
        }
    }
}

/// The block whose shape `of` shows. A plate that can stand in water looks like the one that can't.
fn shown(of: (u16, State)) -> (u16, State) {
    let tables = tables();
    let block = &tables.blocks[usize::from(of.0)];
    let Some(plain) = block.id.strip_prefix("framedblocks:framed_waterloggable_") else { return of };
    let Some(number) = tables.number(&format!("framedblocks:framed_{plain}")) else { return of };
    (number, tables.blocks[usize::from(number)].state(|name| block.get(of.1, name)))
}

/// Cuts a model into the shape of a frame.
fn cut(model: &Model, picture: &Picture, full: u8, pieces: &mut Vec<Piece>) {
    for piece in sides(model) {
        let from = piece.face.cull.expect("sides() gives only these");
        // Quads that don't face the side they lie on are left out, as in the original.
        if piece.face.facing != from || (!picture.all && full & 1 << from as u8 != 0) {
            continue;
        }
        for cut in picture.quads.iter().filter(|cut| cut.from == from) {
            let face = &piece.face;
            let mut quad = Quad::new(face.positions, face.uvs, face.facing, face.light[0]);
            if !quad.apply(&cut.ops) {
                continue;
            }
            let light = face.light.map(|least| if quad.light == face.light[0] { least } else { quad.light });
            let facing = if picture.bent { light::nearest(light::normal(&quad.positions)) } else { cut.facing };
            let face = Face { positions: quad.positions, uvs: quad.uvs, facing, cull: cut.cull, light, ..face.clone() };
            pieces.push(Piece::new(face, piece.smooth));
        }
    }
}

/// `cutTopBottom` and `setPosition`, in sixteenths.
fn square(x0: f32, z0: f32, x1: f32, z1: f32, at: f32) -> Vec<Op> {
    let cut = |edge, to: f32| Op::Cut { edge, one: to / 16.0, two: to / 16.0 };
    vec![cut(Dir::West, 16.0 - x0), cut(Dir::East, x1), cut(Dir::North, 16.0 - z0), cut(Dir::South, z1), Op::Position(at / 16.0)]
}

/// `cutSide` and `setPosition`, in sixteenths, for a piece in the middle.
fn upright(from: f32, y0: f32, to: f32, y1: f32, facing: Dir, at: f32) -> Vec<Op> {
    let cut = |edge, to: f32| Op::Cut { edge, one: to / 16.0, two: to / 16.0 };
    let along = if facing.axis() == 0 { 2 } else { 0 };
    let ends = [cut(Dir::on_axis(along, false), 16.0 - from), cut(Dir::on_axis(along, true), to)];
    vec![cut(Dir::Down, 16.0 - y0), cut(Dir::Up, y1), ends[0], ends[1], Op::Position(at / 16.0)]
}

/// `bakeUvsFromPosition`: the part of a picture that lies where the quad does.
fn flat_uvs(facing: Dir, positions: &[[f32; 3]; 4]) -> [[f32; 2]; 4] {
    positions.map(|[x, y, z]| match facing {
        Dir::Down => [x, 1.0 - z],
        Dir::Up => [x, z],
        Dir::North => [1.0 - x, 1.0 - y],
        Dir::South => [x, 1.0 - y],
        Dir::West => [z, 1.0 - y],
        Dir::East => [1.0 - z, 1.0 - y],
    })
}

pub(crate) fn shade(level: &dyn BlockAndTintGetter, facing: Dir) -> f32 {
    use mod_api::Direction as D;
    level.shade(match facing {
        Dir::Down => D::Down,
        Dir::Up => D::Up,
        Dir::North => D::North,
        Dir::South => D::South,
        Dir::West => D::West,
        Dir::East => D::East,
    })
}

/// The camo seen on side `side` of a frame, at its edge towards `edge`.
fn part_camo<'a>(look: &'a Look, tables: &Tables, of: (u16, State), side: Dir, edge: Option<Dir>) -> Option<&'a Camo> {
    let block: &Block = &tables.blocks[usize::from(of.0)];
    match block.camo_half(tables, of.1, side, edge) {
        Half::First => look.frame.camos[0].as_ref(),
        Half::Second => look.frame.camos[1].as_ref(),
        Half::None | Half::Both => None,
    }
}

/// A model's quads on the six sides of the block. When a side has none of its own, the ones that happen to lie exactly on it count:
/// the original's `getFilteredNullQuads`. Everything else inside a block doesn't show in a frame.
fn sides(model: &Model) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for side in Dir::ALL {
        let mut own: Vec<Face> = model.faces.iter().filter(|face| face.cull == Some(side)).cloned().collect();
        if own.is_empty() {
            let (axis, positive) = (side.axis(), side.positive());
            own = model
                .faces
                .iter()
                .filter(|face| face.cull.is_none() && face.facing == side)
                .filter(|face| {
                    let at = face.positions.map(|p| p[axis]);
                    at.iter().all(|v| *v == at[0]) && if positive { at[0] > 0.9999 } else { at[0] < 0.0001 }
                })
                .map(|face| Face { cull: Some(side), ..face.clone() })
                .collect();
        }
        pieces.extend(own.into_iter().map(|face| Piece::new(face, model.smooth)));
    }
    pieces
}
