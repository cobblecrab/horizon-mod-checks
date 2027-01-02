//! The see-through picture of the block that a click would put down: the original's `GhostBlockRenderer` and the ways that some blocks
//! have there. Each frame goes through these steps, all on the one thread that draws:
//! [`begin`] looks what is in the hand, `src/game/ghost.rs` asks the game how that would stand and whether it fits, [`draw`] makes the
//! quads, and `src/mixins/ghost.rs` hands them over.
use crate::cut::Dir;
use crate::draw::store::Look;
use crate::draw::{self, exact};
use crate::camo::Camo;
use crate::entity::{Placed, block_of, plant_of};
use crate::frame::{Frame, Special};
use crate::settings::{self, Set};
use crate::tables::{Block, tables};
use crate::{bent, blueprint, carried, choose, joined, states};

use std::cell::{Cell, RefCell};

use mod_api::{
    BlockAndTintGetter, BlockMetadata, BlockState, ClientHost, ColorResolver, CrosshairTarget, Direction, FluidState, Hand, Host, HostBlockStates, ItemStack,
    LevelRef, LightLayer,
};

/// What is held.
struct Wish {
    /// The item's own block, for what the player chose. `None`: it is on a blueprint.
    item: Option<u16>,
    stack: ItemStack,
    block: &'static Block,
    frame: Frame,
    /// What the item says about the state.
    properties: Vec<(String, String)>,
}

/// One block of the picture.
struct Pass {
    pos: [i32; 3],
    state: BlockState,
    /// How far it is moved, in blocks.
    by: [f32; 3],
    frame: Frame,
}

#[derive(Default)]
enum Step {
    #[default]
    Nothing,
    /// The game has to say how it would stand.
    Try(Box<Wish>),
    /// The game has to say whether these are free.
    Check(Vec<Pass>, Vec<([i32; 3], BlockState)>),
    Show(Vec<Pass>),
}

/// A corner of a quad: place seen from the camera, place in the texture, colour as `0xAABBGGRR`, sky light times 16 and, eight bits
/// higher, block light times 16.
pub struct Corner {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub color: u32,
    pub light: u32,
}

/// A corner of something that moves: its place in the world, its place in the texture, and its colour and light as [`Corner`] has them.
pub type Moving = ([f64; 3], [f32; 2], u32, u32);

/// A mod's own quads can't be half see-through in Horizon, so these are drawn with the picture.
pub fn moving(sprite: u32, quad: [Moving; 4]) {
    OTHERS.with_borrow_mut(|others| others.push((sprite, quad)));
}

/// Every frame, also with nothing in the hand.
pub fn others(camera: [f64; 3]) {
    let others = OTHERS.take();
    let corner = |(at, uv, color, light): Moving| Corner { pos: std::array::from_fn(|axis| (at[axis] - camera[axis]) as f32), uv, color, light };
    QUADS.with_borrow_mut(|quads| quads.extend(others.into_iter().map(|(sprite, quad)| (sprite, quad.map(corner)))));
}

/// The quads of half a frame, each with the number of its texture, and the colour of the line around them.
pub type Half = (Vec<(u32, [Corner; 4])>, u32);

thread_local! {
    static HALF: RefCell<Option<Half>> = const { RefCell::new(None) };
    /// See-through quads of other things that move, such as the lid of a chest: places in the world.
    static OTHERS: RefCell<Vec<(u32, [Moving; 4])>> = const { RefCell::new(Vec::new()) };
    static STEP: RefCell<Step> = RefCell::default();
    static STRICT: Cell<bool> = const { Cell::new(false) };
    /// The quads of the picture, each with its texture, the furthest first.
    static PICTURE: RefCell<Vec<(u32, [Corner; 4])>> = const { RefCell::new(Vec::new()) };
    /// Each quad with the number of its texture.
    static QUADS: RefCell<Vec<(u32, [Corner; 4])>> = const { RefCell::new(Vec::new()) };
}

const RAILS: [&str; 8] = [
    "minecraft:rail",
    "minecraft:powered_rail",
    "minecraft:detector_rail",
    "minecraft:activator_rail",
    "framedblocks:framed_fancy_rail",
    "framedblocks:framed_fancy_powered_rail",
    "framedblocks:framed_fancy_detector_rail",
    "framedblocks:framed_fancy_activator_rail",
];

/// Whether the player's own body is in the way of every block, also of those that go anywhere: no picture is shown inside a player.
pub fn is_strict() -> bool {
    STRICT.get()
}

/// Looks at what is held and where the player looks.
pub fn begin(host: &dyn ClientHost) {
    QUADS.with_borrow_mut(Vec::clear);
    PICTURE.with_borrow_mut(Vec::clear);
    STEP.set(if settings::on(Set::Ghosts) { look(host).unwrap_or_default() } else { Step::Nothing });
}

fn look(host: &dyn ClientHost) -> Option<Step> {
    let player = host.local_player()?;
    let stack = host.living(player.entity())?.hand_item(host, Hand::Main)?;
    let copied = blueprint::copied(host, &stack);
    let held = host.item_block(stack.item());
    let blocks = host.block_states();
    let rail = held.filter(|held| blocks.name(*held).is_ok_and(|id| RAILS.contains(&id)));
    let own = held.and_then(states::number);
    if copied.is_none() && own.is_none() && rail.is_none() || player.is_spectator(host) == Some(true) {
        return None;
    }
    let CrosshairTarget::Block { pos, state, hit, .. } = host.crosshair_target()? else { return None };
    let pos = [pos.x, pos.y, pos.z];
    if let Some(rail) = rail
        && let Some((slope, lies)) = block_of(host, state).filter(|(block, _)| block.id == "framedblocks:framed_slope")
    {
        // A rail goes on the slope that is there.
        let shape = format!("ascending_{}", slope.get(lies, "facing")?);
        let state = BlockState::of(&blocks, rail, &[]).ok()?.with(&blocks, "shape", &shape).ok()?;
        let frame = own.map(|number| of_item(host, &stack, &tables().blocks[usize::from(number)])).unwrap_or_default();
        return Some(Step::Show(vec![Pass { pos, state, by: [0.0; 3], frame }]));
    }
    let wish = match copied {
        Some((block, frame, properties)) => {
            let stack = ItemStack::of(host.block_item(host.block_key(block.id)?)?);
            Wish { item: None, stack, block, frame: bare(frame), properties }
        }
        None => {
            let number = own?;
            let block = &tables().blocks[usize::from(number)];
            let properties = if block.id == "framedblocks:framed_collapsible_block" { carried::properties(&stack) } else { Vec::new() };
            Wish { item: Some(number), frame: of_item(host, &stack, block), stack, block, properties }
        }
    };
    let number = tables().number(wish.block.id)?;
    if joined::goes_together(number) {
        let item = states::key(number)?;
        let click = joined::Click { item, pos, face: hit.face, point: hit.point };
        let level = player.entity().level(host)?;
        let chosen = wish.item.and_then(choose::picked);
        if let Some(whole) = joined::into(host, level, player, &click, chosen, wish.frame.camos[0].is_some()) {
            return joins(host, level, wish, whole?, pos);
        }
    }
    Some(Step::Try(Box::new(wish)))
}

/// What the original shows of an item: what is in it, and nothing of what was put on it.
fn of_item(host: &dyn Host, stack: &ItemStack, block: &Block) -> Frame {
    bare(carried::frame(host, stack, Special::new(block.id)))
}

fn bare(mut frame: Frame) -> Frame {
    (frame.glowing, frame.intangible, frame.reinforced, frame.emissive) = Default::default();
    frame
}

/// It goes into a block that is there: only what is new is shown.
fn joins(host: &dyn Host, level: LevelRef, wish: Wish, whole: joined::Whole, clicked: [i32; 3]) -> Option<Step> {
    let pos = whole.pos;
    let (block, there) = block_of(host, level.block_state(host, pos)?)?;
    let mut by = [0.0; 3];
    let mut free = vec![(pos, whole.state)];
    let own = match block.id {
        "framedblocks:framed_slab" => block.with(there, "top", if block.is(there, "top") { "false" } else { "true" }),
        "framedblocks:framed_panel" => {
            block.with(there, "facing", crate::place::dir(block.get(there, "facing")?).opposite().name())
        }
        "framedblocks:framed_layered_cube" => {
            let layers: f32 = block.get(there, "layers")?.parse().ok()?;
            by = crate::place::dir(block.get(there, "facing")?).normal().map(|to| to as f32 * layers / 8.0);
            block.with(there, "layers", "1")
        }
        _ => {
            let faces = |own| block.get(own, "faces").and_then(|faces| faces.parse::<u8>().ok()).unwrap_or(0);
            let new = faces(states::of(&host.block_states(), whole.state)?.1) & !faces(there);
            block.with(there, "faces", &Some(new).filter(|new| *new != 0)?.to_string())
        }
    };
    let state = states::made(&host.block_states(), tables().number(block.id)?, own)?;
    if matches!(block.id, "framedblocks:framed_slab" | "framedblocks:framed_panel") {
        // Into the block the player looks at it always goes, also when somebody stands there.
        free = if pos == clicked { Vec::new() } else { vec![(pos, state)] };
    }
    let passes = vec![Pass { pos, state, by, frame: wish.frame }];
    Some(if free.is_empty() { Step::Show(passes) } else { Step::Check(passes, free) })
}

/// For a click at `pos`: what the game should try to put down. [`tried`] has to follow.
pub fn tries(pos: [i32; 3], face: [i32; 3], point: [f64; 3]) -> Option<ItemStack> {
    STEP.with_borrow(|step| {
        let Step::Try(wish) = step else { return None };
        if let Some(item) = wish.item {
            choose::preview(item, pos, face, point);
        }
        Some(wish.stack.clone())
    })
}

/// Where the game would put it, and how it would stand there.
pub fn tried(placed: Option<([i32; 3], BlockState)>) {
    choose::previewed();
    let step = STEP.take();
    let Step::Try(wish) = step else { return };
    STEP.set(placed.and_then(|(pos, state)| stands(*wish, pos, state)).unwrap_or_default());
}

fn stands(wish: Wish, pos: [i32; 3], state: BlockState) -> Option<Step> {
    let (game, _) = draw::game::game()?;
    let (number, mut own) = states::known(state)?;
    let block = &tables().blocks[usize::from(number)];
    for (name, value) in &wish.properties {
        own = block.with(own, name, value);
    }
    if block.id == "framedblocks:framed_collapsible_copycat_block"
        && let Special::Pushed(offsets) = wish.frame.special
    {
        own = block.with(own, "solid_faces", &bent::solid_faces(offsets).to_string());
    }
    let made = |own| states::made(game.metadata(), number, own);
    let mut passes = vec![Pass { pos, state: made(own)?, by: [0.0; 3], frame: wish.frame.clone() }];
    if matches!(block.id, "framedblocks:framed_door" | "framedblocks:framed_iron_door") {
        let mut frame = wish.frame;
        frame.camos.swap(0, 1);
        passes.push(Pass { pos: [pos[0], pos[1] + 1, pos[2]], state: made(block.with(own, "half", "upper"))?, by: [0.0; 3], frame });
    }
    let free = passes.iter().map(|pass| (pass.pos, passes[0].state)).collect();
    Some(Step::Check(passes, free))
}

/// Whether nothing may stand in the way of these. [`checked`] has to follow.
pub fn checks() -> Vec<([i32; 3], BlockState)> {
    let free = STEP.with_borrow(|step| if let Step::Check(_, free) = step { free.clone() } else { Vec::new() });
    STRICT.set(!free.is_empty());
    free
}

pub fn checked(free: bool) {
    STRICT.set(false);
    STEP.set(match STEP.take() {
        Step::Check(passes, _) if free => Step::Show(passes),
        Step::Check(..) => Step::Nothing,
        other => other,
    });
}

/// Makes the quads of the picture.
pub fn draw(host: &dyn ClientHost, camera: [f64; 3]) {
    let Step::Show(passes) = STEP.take() else { return };
    let alpha = settings::get(Set::GhostOpacity) as u32;
    PICTURE.with_borrow_mut(|quads| {
        for pass in passes {
            let plant = plant_of(host, &pass.frame);
            let look = Look::new(pass.frame, [None; 2], plant);
            let around = Live { host, pos: pass.pos, state: pass.state };
            let lamps = settings::on(Set::OtherGhosts).then(|| lamps(&around));
            for (sprite, mut corners) in draw::ghost::quads(&around, pass.pos, pass.state, look) {
                if let Some(lamps) = &lamps {
                    let left = lit(lamps, across(corners.positions));
                    corners.colors = corners.colors.map(|color| [16, 8, 0].map(|at| ((color >> at & 255) as f32 * left).round() as u32).into_iter().fold(0, |all, one| all << 8 | one));
                }
                quads.push((sprite, corners_of(&corners, pass.pos, pass.by, camera, alpha)));
            }
        }
        quads.retain(|(_, corners)| faces_camera(corners));
        let far = |corners: &[Corner; 4]| (0..3).map(|axis| corners.iter().map(|corner| corner.pos[axis]).sum::<f32>().powi(2)).sum::<f32>();
        quads.sort_by(|(_, one), (_, two)| far(two).total_cmp(&far(one)));
    });
}

/// Where the light on items comes from in this world (`Lighting`): from below too in the Nether, which is the one where a lower side is bright.
fn lamps(around: &Live<'_>) -> [[f32; 3]; 2] {
    let length = 1.53_f32.sqrt();
    let below = if draw::shade(around, Dir::Down) > 0.8 { -1.0 } else { 1.0 };
    [[0.2, 1.0, -0.7], [-0.2, below, 0.7]].map(|lamp| lamp.map(|v| v / length))
}

/// How much of its colour a side keeps under `lamps` (`minecraft_mix_light`): the original's other way to draw the picture is that of an item.
fn lit(lamps: &[[f32; 3]; 2], normal: [f32; 3]) -> f32 {
    let length = normal.iter().map(|part| part * part).sum::<f32>().sqrt().max(f32::MIN_POSITIVE);
    let light = lamps.map(|lamp| ((0..3).map(|axis| lamp[axis] * normal[axis]).sum::<f32>() / length).max(0.0));
    ((light[0] + light[1]) * 0.6 + 0.4).min(1.0)
}

/// Where the front of a quad looks, also one that slopes. It isn't one long.
fn across([a, b, c, d]: [[f32; 3]; 4]) -> [f32; 3] {
    // Across the middle, because two corners of a triangle lie at the same place.
    let [one, two] = [(a, c), (b, d)].map(|(from, to)| -> [f32; 3] { std::array::from_fn(|axis| to[axis] - from[axis]) });
    std::array::from_fn(|i| one[(i + 1) % 3] * two[(i + 2) % 3] - one[(i + 2) % 3] * two[(i + 1) % 3])
}

/// Whether the front of a quad is seen: places are counted from the camera.
fn faces_camera(corners: &[Corner; 4]) -> bool {
    let places = corners.each_ref().map(|corner| corner.pos);
    across(places).iter().zip(places[0]).map(|(normal, place)| normal * place).sum::<f32>() < 0.0
}

/// A little bigger, so that it doesn't flicker in what it takes the place of, such as snow.
const SCALE: f32 = 1.0001;

fn corners_of(quad: &exact::Corners, pos: [i32; 3], by: [f32; 3], camera: [f64; 3], alpha: u32) -> [Corner; 4] {
    std::array::from_fn(|i| {
        let [r, g, b] = [16, 8, 0].map(|shift| quad.colors[i] >> shift & 255);
        Corner {
            pos: std::array::from_fn(|axis| {
                let off = (f64::from(pos[axis]) - camera[axis]) as f32;
                off + by[axis] + 0.5 + (quad.positions[i][axis] - 0.5) * SCALE
            }),
            uv: quad.uvs[i],
            color: alpha << 24 | b << 16 | g << 8 | r,
            light: quad.coords[i] >> 16 & 255 | (quad.coords[i] & 255) << 8,
        }
    })
}

/// The half of a double frame that the player looks at, in red or in green: the original's `DoubleBlockPartIndicatorRenderer`, which is
/// only there with its setting on.
pub fn half(host: &dyn ClientHost, camera: [f64; 3]) {
    HALF.set(None);
    if settings::on(Set::HalfOutlines) {
        HALF.set(half_of(host, camera));
    }
}

fn half_of(host: &dyn ClientHost, camera: [f64; 3]) -> Option<Half> {
    let CrosshairTarget::Block { pos, state, hit, .. } = host.crosshair_target()? else { return None };
    let (block, own) = block_of(host, state).filter(|(block, _)| block.double())?;
    let player = host.local_player()?;
    let level = player.entity().level(host)?;
    let pos = [pos.x, pos.y, pos.z];
    let second = Placed::at(host, level, pos)?.second_hit(host, player, &hit);
    let (number, own) = block.parts(own)?[usize::from(second)];
    let state = states::made(&host.block_states(), number, own)?;
    let stone = Camo::block(host.block_state_default(host.block_key("minecraft:stone")?)?);
    let look = Look::new(Frame { camos: [Some(stone), None], ..Frame::default() }, [None; 2], None);
    let quads = draw::ghost::quads(&Live { host, pos, state }, pos, state, look);
    let quads = quads.into_iter().map(|(sprite, quad)| (sprite, corners_of(&quad, pos, [0.0; 3], camera, 0xFF))).collect();
    Some((quads, if second { 0x00FF00 } else { 0xFF0000 }))
}

pub fn take_half() -> Option<Half> {
    HALF.take()
}

/// The quads for this frame. The room they were in is used again.
pub fn take(mut use_one: impl FnMut(u32, &[Corner; 4])) {
    QUADS.with_borrow_mut(|quads| quads.drain(..).for_each(|(sprite, quad)| use_one(sprite, &quad)));
}

/// The same for the picture of what would be put down, with the names of the textures: it is drawn after water, glass and the lines
/// around a block, so that these are seen through it.
pub fn take_picture(mut use_one: impl FnMut(u32, Option<&str>, &[Corner; 4])) {
    let game = draw::game::game();
    PICTURE.with_borrow_mut(|quads| {
        for (sprite, quad) in quads.drain(..) {
            use_one(sprite, game.as_ref().and_then(|(game, _)| game.sprite(sprite)), &quad);
        }
    });
}

/// `BlockRenderFakeLevel`: the block that isn't there, alone in the air and in full light, wherever it is.
struct Live<'a> {
    host: &'a dyn ClientHost,
    pos: [i32; 3],
    state: BlockState,
}

impl Live<'_> {
    fn default(&self, id: &str) -> Option<BlockState> {
        self.host.block_state_default(self.host.block_key(id)?)
    }
}

impl BlockAndTintGetter for Live<'_> {
    fn block_state(&self, pos: [i32; 3]) -> BlockState {
        if pos == self.pos {
            return self.state;
        }
        self.default("minecraft:air").unwrap_or(self.state)
    }
    fn fluid_state(&self, _: [i32; 3]) -> Option<FluidState> {
        None
    }
    fn brightness(&self, _: LightLayer, _: [i32; 3]) -> i32 {
        15
    }
    fn raw_brightness(&self, pos: [i32; 3], darker: i32) -> i32 {
        self.brightness(LightLayer::Block, pos).max(self.brightness(LightLayer::Sky, pos) - darker)
    }
    fn can_see_sky(&self, pos: [i32; 3]) -> bool {
        self.brightness(LightLayer::Sky, pos) == 15
    }
    /// `CardinalLighting`: the Nether has its own.
    fn shade(&self, face: Direction) -> f32 {
        let nether = self.host.dimension() == "minecraft:the_nether";
        match face {
            Direction::Down | Direction::Up if nether => 0.9,
            Direction::Down => 0.5,
            Direction::Up => 1.0,
            Direction::North | Direction::South => 0.8,
            _ => 0.6,
        }
    }
    /// The game only tells the colour of a block, so this asks for one with that kind of colour.
    fn block_tint(&self, pos: [i32; 3], resolver: ColorResolver) -> u32 {
        let id = match resolver {
            ColorResolver::Grass => "minecraft:short_grass",
            ColorResolver::Foliage => "minecraft:oak_leaves",
            ColorResolver::DryFoliage => "minecraft:leaf_litter",
            ColorResolver::Water => "minecraft:water",
            _ => return 0xFFFF_FFFF,
        };
        self.default(id).and_then(|state| self.host.block_tint_color(state, 0, pos)).map_or(0xFFFF_FFFF, |color| color | 0xFF00_0000)
    }
    fn min_y(&self) -> i32 {
        -64
    }
    fn height(&self) -> i32 {
        384
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slope_is_lit_by_where_it_really_looks() {
        let top = across([[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]);
        assert!(top[1] > 0.0 && top[0] == 0.0 && top[2] == 0.0);
        // Up to the south, so it looks up and to the north.
        let slope = across([[0.0, 0.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 0.0, 0.0]]);
        assert!(slope[1] > 0.0 && slope[2] == -slope[1]);
        let lamps = [[0.2, 1.0, -0.7], [-0.2, 1.0, 0.7]].map(|lamp: [f32; 3]| lamp.map(|v| v / 1.53_f32.sqrt()));
        assert_eq!(lit(&lamps, top), 1.0);
        // 1.7 and 0.3 of the square root of half, over the lamps' length.
        let light = (0.4 + 0.6 * 2.0 * 0.5_f32.sqrt() / 1.53_f32.sqrt()).min(1.0);
        assert!((lit(&lamps, slope) - light).abs() < 1e-5);
        assert!((lit(&lamps, [1.0, 0.0, 0.0]) - (0.4 + 0.6 * 0.2 / 1.53_f32.sqrt())).abs() < 1e-5);
    }
}
