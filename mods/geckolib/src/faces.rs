//! Faces on their way to the screen. Horizon's own helpers can't draw them as GeckoLib does (a face of theirs is always lit as if it
//! were of length 1, and half transparent pixels always let light through), so they go along beside a call that draws nothing:
//! `src/mixins/faces.rs` picks them up there and hands them to the game as they are.
use crate::pose::Matrix;
use crate::render_state::Frame;
use crate::render_type::Material;
use crate::resources::Id;
use mod_api::{BlockEntityDrawContext, ClientHost, ItemDisplayContext, ItemStack, ModelPart, PartPose};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// `LightCoordsUtil.FULL_BRIGHT`, as Horizon writes light: 16 times the sky's, and 16 times that of blocks 8 bits further.
pub const FULL_BRIGHT: u32 = 0xF0F0;
/// `LightCoordsUtil.FULL_SKY`: as bright as outside at this time of day.
pub const FULL_SKY: u32 = 0x00F0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub corners: [[f32; 3]; 4],
    /// Each between 0 and 1 of the picture.
    pub uv: [[f32; 2]; 4],
    /// Not always of length 1: see `Matrix`.
    pub normal: [f32; 3],
}

/// The red of something hurt, or how white something is that's about to explode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    Hurt,
    /// 0 to 15.
    White(u8),
}

impl Overlay {
    /// From what the original keeps in one number (`OverlayTexture.pack`): how white in the lower half, and 3 above for hurt, 10 for not.
    pub fn from_packed(packed: u32) -> Self {
        match (packed & 0xFFFF, packed >> 16) {
            (_, 0..8) => Self::Hurt,
            (0, _) => Self::None,
            (white, _) => Self::White(white.min(15) as u8),
        }
    }
    pub fn packed(self) -> u32 {
        match self {
            Self::None => NO_OVERLAY,
            Self::Hurt => 3 << 16,
            Self::White(white) => NO_OVERLAY | u32::from(white),
        }
    }
}

pub const NO_OVERLAY: u32 = 10 << 16;

/// Faces with one picture, drawn one way.
#[derive(Clone, Debug)]
pub struct Batch {
    pub faces: Vec<Face>,
    pub texture: Id,
    pub material: Material,
    /// `0xAARRGGBB`.
    pub color: u32,
    pub light: u32,
    pub overlay: Overlay,
    /// `RenderType::nearer`.
    pub nearer: bool,
    /// The faces' places are measured on this picture, and drawn with `texture`, which may be larger or smaller.
    pub measured_on: Option<Id>,
}

/// What the change in the game is asked for.
#[derive(Clone, Debug)]
pub enum Ask {
    /// Draws faces where the drawing is now.
    Draw(Batch),
    /// Goes on drawing at this place, turned and scaled like it.
    Enter(Matrix),
    /// Tells `answer` about this frame.
    Frame,
    /// Tells `answer_mob` about the mob with this id.
    Mob(u32),
    /// Tells `answer_held` what the mob with this id holds.
    Held(u32),
    /// Draws this item where the drawing is now, as the game does for whoever holds it.
    Item { stack: ItemStack, display: ItemDisplayContext, holder: Holder },
    /// Does what `take_for_host` gives.
    Host,
    /// What is drawn between these two is armour, and it's seen through a body that is see-through.
    ArmorFrom,
    ArmorTo,
}

/// Who holds an item: a compass points from there, and a bow that is being drawn looks like it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holder {
    pub id: u32,
    pub hand: Option<Hand>,
}

/// Which stack of its holder an item is. Only one from a hand can be the one in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Main,
    Off,
}

/// What the game itself knows of a mob, and tells no mod.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MobNow {
    pub swinging: bool,
    pub dead: bool,
    pub shaking: bool,
    pub sprinting: bool,
    pub crouching: bool,
    pub invisible: bool,
    /// It flies ahead with a Riptide trident.
    pub spinning: bool,
    /// `walkAnimation.speed()`.
    pub walk_speed: f32,
    /// Where its body looks, between the last tick and this one.
    pub body_yaw: f32,
    /// How high its eyes are when it stands.
    pub eye_height: f32,
    pub height: f32,
}

/// What a mob holds, which the game tells no mod either.
#[derive(Clone, Debug, Default)]
pub struct Held {
    pub main_hand: Option<ItemStack>,
    pub off_hand: Option<ItemStack>,
    /// Its main hand is the left one.
    pub left_handed: bool,
    /// Whether each of the two is a shield.
    pub shields: [bool; 2],
}

/// Something to do with the whole game at hand.
pub type ForHost = Box<dyn FnOnce(&dyn ClientHost)>;

thread_local! {
    static WAITING: RefCell<Option<Ask>> = const { RefCell::new(None) };
    /// A part without anything in it: all it does is get to the change in the game.
    static EMPTY: ModelPart = ModelPart::new(Vec::new(), Vec::new(), PartPose::ZERO);
    static FOR_HOST: RefCell<Option<ForHost>> = const { RefCell::new(None) };
    static ANSWER: Cell<Frame> = Cell::default();
    static HELD: Cell<Option<Held>> = const { Cell::new(None) };
    static MOB: Cell<Option<MobNow>> = const { Cell::new(None) };
}

/// What waits to be done, for the change in the game that does it.
pub fn take() -> Option<Ask> {
    WAITING.take()
}

fn ask(draw: &mut dyn BlockEntityDrawContext, ask: Ask) {
    WAITING.set(Some(ask));
    EMPTY.with(|part| draw.model_part(part, "", 0));
    // Without the change in the game, for example in a test, nobody took it.
    WAITING.set(None);
}

/// What the game knows about this frame.
pub(crate) fn frame(draw: &mut dyn BlockEntityDrawContext) -> Frame {
    ANSWER.take();
    ask(draw, Ask::Frame);
    ANSWER.take()
}
/// The answer to `Ask::Frame`.
pub fn answer(frame: Frame) {
    ANSWER.set(frame);
}

/// `None` when it isn't a mob.
pub(crate) fn mob(draw: &mut dyn BlockEntityDrawContext, id: u32) -> Option<MobNow> {
    MOB.take();
    ask(draw, Ask::Mob(id));
    MOB.take()
}
/// The answer to `Ask::Mob`.
pub fn answer_mob(mob: Option<MobNow>) {
    MOB.set(mob);
}

/// `None` when it isn't a mob.
pub fn held(draw: &mut dyn BlockEntityDrawContext, id: u32) -> Option<Held> {
    HELD.take();
    ask(draw, Ask::Held(id));
    HELD.take()
}
/// The answer to `Ask::Held`.
pub fn answer_held(held: Option<Held>) {
    HELD.set(held);
}

pub(crate) fn item(draw: &mut dyn BlockEntityDrawContext, stack: ItemStack, display: ItemDisplayContext, holder: Holder) {
    ask(draw, Ask::Item { stack, display, holder });
}

/// Asks the game what a mod can't ask while something is drawn. `None` only where there is no game, as in a test.
pub(crate) fn with_host<T: 'static>(draw: &mut dyn BlockEntityDrawContext, then: impl FnOnce(&dyn ClientHost) -> T + 'static) -> Option<T> {
    let answer = Rc::new(Cell::new(None));
    let put = answer.clone();
    FOR_HOST.set(Some(Box::new(move |host| put.set(Some(then(host))))));
    ask(draw, Ask::Host);
    FOR_HOST.set(None);
    answer.take()
}
pub fn take_for_host() -> Option<ForHost> {
    FOR_HOST.take()
}

pub(crate) fn armor_from_here(draw: &mut dyn BlockEntityDrawContext) {
    ask(draw, Ask::ArmorFrom);
}
pub(crate) fn armor_to_here(draw: &mut dyn BlockEntityDrawContext) {
    ask(draw, Ask::ArmorTo);
}

/// Draws faces where `draw` is now.
pub fn draw(draw: &mut dyn BlockEntityDrawContext, batch: Batch) {
    if !batch.faces.is_empty() {
        ask(draw, Ask::Draw(batch));
    }
}

/// From here on, `draw` draws at this place. Put it between `push` and `pop`.
pub fn enter(draw: &mut dyn BlockEntityDrawContext, place: Matrix) {
    ask(draw, Ask::Enter(place));
}

impl Face {
    /// Java's pictures repeat outside 0 to 1. In Horizon there's another picture beside them, so a face that goes over an edge is cut
    /// into pieces that don't.
    pub fn pieces(&self, mut each: impl FnMut(Face)) {
        const NEARLY: f32 = 1.0e-5;
        let flat: Vec<f32> = self.uv.iter().flatten().copied().collect();
        if flat.iter().chain(self.corners.iter().flatten()).any(|v| !v.is_finite()) {
            return;
        }
        if flat.iter().all(|v| (-NEARLY..=1.0 + NEARLY).contains(v)) {
            each(Face { uv: self.uv.map(|uv| uv.map(|v| v.clamp(0.0, 1.0))), ..*self });
            return;
        }
        let corner = |i: usize| Corner { pos: self.corners[i], uv: self.uv[i] };
        for column in cut([0, 1, 2, 3].map(corner).to_vec(), 0) {
            for piece in cut(column, 1) {
                // A fan of faces with four corners; the last one may have two corners in one place.
                for i in (1..piece.len() - 1).step_by(2) {
                    let four = [piece[0], piece[i], piece[i + 1], piece[(i + 2).min(piece.len() - 1)]];
                    each(Face { corners: four.map(|c| c.pos), uv: four.map(|c| c.uv), normal: self.normal });
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Corner {
    pos: [f32; 3],
    uv: [f32; 2],
}

/// Cuts at every whole number of `axis`, and moves each piece to between 0 and 1.
fn cut(shape: Vec<Corner>, axis: usize) -> Vec<Vec<Corner>> {
    let range = |shape: &[Corner]| {
        let values = shape.iter().map(|c| c.uv[axis]);
        (values.clone().fold(f32::MAX, f32::min), values.fold(f32::MIN, f32::max))
    };
    let (low, high) = range(&shape);
    // A picture that repeats more often than this over one face is only noise, and would take the game's room for faces.
    const MOST: f32 = 1024.0;
    let (first, last) = (low.floor(), if high > low { high.ceil() } else { low.floor() + 1.0 });
    let last = last.min(first + MOST);
    let mut out = Vec::new();
    let mut tile = first;
    while tile < last {
        let piece = keep(&keep(&shape, axis, tile, 1.0), axis, tile + 1.0, -1.0);
        if piece.len() > 2 {
            let moved = |c: &Corner| {
                let mut c = *c;
                c.uv[axis] = (c.uv[axis] - tile).clamp(0.0, 1.0);
                c
            };
            let piece: Vec<Corner> = piece.iter().map(moved).collect();
            let (from, to) = range(&piece);
            // Of a face that only touches the edge there's nothing to see, unless all of it has this one place on the picture.
            if to - from > 1.0e-6 || high - low <= 1.0e-6 {
                out.push(piece);
            }
        }
        tile += 1.0;
    }
    out
}

/// The part of a shape on one side of a line.
fn keep(shape: &[Corner], axis: usize, line: f32, side: f32) -> Vec<Corner> {
    let mut out = Vec::with_capacity(shape.len() + 2);
    for (i, a) in shape.iter().enumerate() {
        let b = &shape[(i + 1) % shape.len()];
        let (da, db) = ((a.uv[axis] - line) * side, (b.uv[axis] - line) * side);
        if da >= 0.0 {
            out.push(*a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let t = da / (da - db);
            let mut middle = Corner {
                pos: std::array::from_fn(|i| a.pos[i] + (b.pos[i] - a.pos[i]) * t),
                uv: std::array::from_fn(|i| a.uv[i] + (b.uv[i] - a.uv[i]) * t),
            };
            middle.uv[axis] = line;
            out.push(middle);
        }
    }
    out
}

/// Where the pictures GeckoLib needs are in the game's own big picture, most fitting first.
///
/// The game keeps the pictures of every mod's `textures/entity` there, but not those of every folder, and it draws half transparent
/// pixels half transparent. So `src/game/pictures.rs` adds, for mods with GeckoLib models, what's missing, and a solid copy of each
/// picture with half transparent pixels.
pub fn sprites(texture: &Id, material: Material) -> impl Iterator<Item = String> {
    let path = texture.path.strip_prefix("textures/").unwrap_or(&texture.path);
    let path = path.strip_suffix(".png").unwrap_or(path);
    let solid = matches!(material, Material::Cutout | Material::CutoutCull | Material::Outline);
    let namespace = &texture.namespace;
    let own = if namespace == "minecraft" { path.to_owned() } else { format!("{namespace}:{path}") };
    let ours = |kind: &str| format!("{namespace}:{ADDED}/{kind}/{path}");
    [solid.then(|| ours(SOLID)), Some(ours(PLAIN)), Some(own)].into_iter().flatten()
}

/// The folder of the added pictures: inside `entity`, because the game takes all of that.
pub const ADDED: &str = "entity/geckolib_added";
pub const SOLID: &str = "solid";
pub const PLAIN: &str = "plain";

/// Makes a picture (RGBA) as `entityCutout` shows it: a pixel is there or it isn't. `None` when it's like that already.
pub fn solid(rgba: &mut [u8]) -> Option<()> {
    let mut changed = None;
    for alpha in rgba.iter_mut().skip(3).step_by(4) {
        // The original leaves out what's less than a tenth there.
        let there = if f32::from(*alpha) / 255.0 < 0.1 { 0 } else { 255 };
        if *alpha != there {
            *alpha = there;
            changed = Some(());
        }
    }
    changed
}

/// Says once that a picture isn't there. The game draws the purple and black squares.
pub fn missing(texture: &Id) {
    if texture.path == MISSING {
        return;
    }
    crate::resources::once(format!("Missing resource: {texture}"));
}

/// `MissingTextureAtlasSprite`: the purple and black squares, asked for by name.
pub const MISSING: &str = "missingno";
