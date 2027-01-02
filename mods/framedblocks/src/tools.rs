//! What the tools do to a frame: the key, the wrench and the hammer. `ShapeLockableBlock`, `IFramedBlock.handleUse`,
//! `handleBlockLeftClick` of every block, `handleDeform` and `TargetCalculator` of the original.
use crate::bent;
use crate::cut::Dir;
use crate::entity::{Placed, is, in_tag};
use crate::frame::Special;
use crate::held;
use crate::settings;
use crate::tables::{Block, State, tables};

use mod_api::{
    CanPerformActionEvent, ClientHost, Component, CraftingRemainderEvent, Hand, Host, HostBlockStates, HostSide, InteractionResult, ItemPart,
    ItemStack, PlayerRef, Registrar, ServerHost, StructureRotation, Tag, Text, TooltipEvent, UseItemEvent,
};
use mod_api::text::TextStyle;

pub const HAMMER: &str = "framedblocks:framed_hammer";
pub const WRENCH: &str = "framedblocks:framed_wrench";
const KEY: &str = "framedblocks:framed_key";

/// How far a block can be pushed, and how high the first half of an adjustable double block can be.
const DEEPEST: u8 = 16;
const HEIGHTS: std::ops::RangeInclusive<i32> = 1..=15;
/// How far the original looks for the side that is hit.
const REACH: f64 = 10.0;

/// `framedblocks:wrench_mode`: whether the wrench turns a block its second way.
pub struct Second;

impl Component for Second {
    type Value = bool;
    fn id(&self) -> &str {
        "framedblocks:wrench_mode"
    }
    fn decode(&self, value: &Tag) -> Option<bool> {
        let Tag::String(mode) = value else { return None };
        match &*mode.to_string_lossy() {
            "primary" => Some(false),
            "secondary" => Some(true),
            _ => None,
        }
    }
    fn encode(&self, value: bool) -> Tag {
        Tag::String(if value { "secondary" } else { "primary" }.into())
    }
}

/// `Utils.isWrenchRotationTool`.
pub fn turns(host: &dyn Host, stack: &ItemStack) -> bool {
    is(host, stack, WRENCH) || in_tag(host, stack, "c:tools/wrench") && !in_tag(host, stack, "framedblocks:complex_wrench")
}

/// What a tool does to a block by a right click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Use {
    Lock,
    Turn { state: State, clockwise: bool, inside: Option<bool> },
    /// The wrench can't turn this one.
    Fails,
}

pub fn used(host: &dyn Host, (block, own): (&Block, State), player: PlayerRef, main_hand: bool, stack: &ItemStack) -> Option<Use> {
    if main_hand && block.property("locked").is_some() && is(host, stack, KEY) {
        return Some(Use::Lock);
    }
    if !turns(host, stack) {
        return None;
    }
    let clockwise = !player.entity().is_shift_key_down(host).unwrap_or(false);
    let turn = 5 + 2 * usize::from(stack.get(&Second).unwrap_or(false)) + usize::from(!clockwise);
    let (state, inside) = (block.turned(own, turn), block.turns_inside(own, turn));
    Some(if state != own || inside == Some(true) { Use::Turn { state, clockwise, inside } } else { Use::Fails })
}

pub fn act(host: &mut dyn ServerHost, placed: &mut Placed, player: PlayerRef, act: Use) {
    let (block, own) = (placed.block, placed.own);
    match act {
        Use::Fails => {}
        Use::Lock => {
            let locked = block.is(own, "locked");
            let (word, color) = if locked { ("unlocked", "green") } else { ("locked", "red") };
            let mut style = TextStyle::default();
            style.color = Some(color.into());
            let word = Text::translate(format!("msg.framedblocks.lock_state.{word}"), vec![]).with_style(style);
            let _ = player.action_bar(host, Text::translate("msg.framedblocks.lock_state", vec![word]));
            placed.set_state(host, block.with(own, "locked", if locked { "false" } else { "true" }));
        }
        Use::Turn { state, clockwise, inside } => {
            if state != own {
                placed.set_state(host, state);
            }
            if inside == Some(false) {
                return;
            }
            let rotation = if clockwise { StructureRotation::Clockwise90 } else { StructureRotation::Counterclockwise90 };
            let quarters = if clockwise { 1 } else { 3 };
            let mut special = placed.frame.special.clone();
            if let Special::Pushed(offsets) = &mut special {
                let turned = bent::turned(block, state, *offsets, None, quarters);
                if turned == *offsets {
                    return;
                }
                *offsets = turned;
            }
            let pos = placed.pos;
            let blocks = host.block_states();
            let camos = placed.frame.camos.clone().map(|camo| {
                camo.map(|mut camo| {
                    if let Some(fluid) = camo.flowing_around(quarters) {
                        return fluid;
                    }
                    camo.state = blocks.rotated(camo.state, pos, rotation).unwrap_or(camo.state);
                    camo
                })
            });
            placed.change(host, |frame| {
                frame.special = special;
                frame.camos = camos;
            });
        }
    }
}

/// What a tool does to a block by a left click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    State(State),
    /// The other kind of the same pressure plate.
    Swap(&'static str, State),
    /// A collapsible block, at these corners, from this side.
    Corners { from: Dir, was: Option<Dir>, corners: [bool; 4] },
    Side(Dir),
    Half { higher: bool },
    /// What hangs in an item frame is taken out.
    Take,
    /// The tool hits it, and nothing changes.
    Nothing,
}

/// `handleBlockLeftClick`. `None`: the block is dug as usual.
pub fn hits(host: &dyn Host, placed: &Placed, player: PlayerRef, stack: Option<&ItemStack>) -> Option<Hit> {
    let (block, own) = (placed.block, placed.own);
    let flip = |name: &str| Hit::State(block.with(own, name, if block.is(own, name) { "false" } else { "true" }));
    let next = |name: &str| {
        let at = block.property(name)?;
        let count = block.properties[at].values.len() as u8;
        Some(Hit::State(block.with_value(own, at, (block.value(own, at) + 1) % count)))
    };
    // Also a ray that hits nothing says from which side it came.
    let picked = || player.entity().pick(host, REACH);
    let side = |face: mod_api::BlockFace| Dir::ALL[face as usize];
    let sneaks = player.entity().is_shift_key_down(host).unwrap_or(false);
    let name = block.id.split_once(':')?.1;
    if held::is_item_frame(block) && !stack.is_some_and(|stack| is(host, stack, HAMMER)) {
        return matches!(placed.frame.special, Special::Held { item: Some(_), .. }).then_some(Hit::Take);
    }
    let stack = stack?;
    if is(host, stack, WRENCH) {
        return match name {
            "framed_collapsible_block" => Some(flip("rot_split_line")),
            "framed_one_way_window" => {
                if settings::server().windows_have_owners && placed.frame.special != Special::Owned(Some(player.uuid())) {
                    return None;
                }
                let face = if sneaks { "none" } else { picked().map(|hit| side(hit.face).name())? };
                Some(Hit::State(block.with(own, "face", face)))
            }
            _ => ["alt_slope", "copycat_style"].into_iter().find(|name| block.property(name).is_some()).map(flip),
        };
    }
    if !is(host, stack, HAMMER) {
        return None;
    }
    if name.ends_with("_pressure_plate") {
        let other = match name.strip_prefix("framed_waterloggable_") {
            Some(rest) => format!("framedblocks:framed_{rest}"),
            None => format!("framedblocks:{}", name.replacen("framed_", "framed_waterloggable_", 1)),
        };
        let other = tables().block(&other)?;
        let style = block.get(own, "copycat_style").unwrap_or("false");
        return Some(Hit::Swap(other.id, other.with(other.default_state(), "copycat_style", style)));
    }
    match name {
        "framed_collapsible_block" => {
            let Some(hit) = picked() else { return Some(Hit::Nothing) };
            Some(corners_hit(host, placed, player, side(hit.face), hit.location).unwrap_or(Hit::Nothing))
        }
        "framed_collapsible_copycat_block" => Some(picked().map_or(Hit::Nothing, |hit| Hit::Side(side(hit.face)))),
        _ if name.starts_with("framed_adj_double_") => {
            let (facing, from) = (bent::facing(block, own)?, side(picked()?.face));
            (from.axis() == facing.axis()).then_some(Hit::Half { higher: (from == facing.opposite()) != sneaks })
        }
        _ => {
            let has = |names: &[&'static str]| names.iter().copied().find(|name| block.property(name).is_some());
            has(&["rotate_texture", "thick", "leather", "offset"]).map(flip).or_else(|| next(has(&["latch", "chain"])?))
        }
    }
}

pub fn hit(host: &mut dyn ServerHost, placed: &mut Placed, player: PlayerRef, hit: Hit) {
    let sneaks = player.entity().is_shift_key_down(host).unwrap_or(false);
    match hit {
        Hit::Nothing => {}
        Hit::Take => held::take(host, placed, player),
        Hit::State(state) => {
            if state != placed.own {
                placed.set_state(host, state);
            }
        }
        Hit::Swap(id, state) => placed.become_other(host, id, state),
        Hit::Side(side) => {
            let Special::Pushed(offsets) = placed.frame.special else { return };
            let by = bent::sides(offsets);
            let own = by[side as usize];
            let to = match sneaks {
                true if own > 0 => own - 1,
                false if own + by[side.opposite() as usize] < 15 => own + 1,
                _ => return,
            };
            let offsets = bent::with_side(offsets, side, to);
            placed.change(host, |frame| frame.special = Special::Pushed(offsets));
            let state = placed.block.with(placed.own, "solid_faces", &bent::solid_faces(offsets).to_string());
            if state != placed.own {
                placed.set_state(host, state);
            }
        }
        Hit::Half { higher } => {
            let Special::Halved(height) = placed.frame.special else { return };
            let to = if higher { height + 1 } else { height - 1 };
            if HEIGHTS.contains(&to) {
                placed.change(host, |frame| frame.special = Special::Halved(to));
            }
        }
        Hit::Corners { from, was, corners } => {
            for (at, _) in corners.into_iter().enumerate().filter(|(_, hit)| *hit) {
                let Special::Pushed(offsets) = placed.frame.special else { return };
                let by = bent::corners(offsets)[at];
                let to = match sneaks {
                    true if was.is_some() && by > 0 => by - 1,
                    false if by < DEEPEST => by + 1,
                    _ => continue,
                };
                push(host, placed, at, to, from, was);
                for (step, corner) in bent::neighbours(from, at) {
                    let pos = std::array::from_fn(|axis| placed.pos[axis] + step[axis]);
                    if let Some(mut next) = Placed::at(host, placed.level, pos).filter(|next| next.block.id == placed.block.id) {
                        let was = collapsed(&next);
                        if was.is_none_or(|was| was == from) {
                            push(host, &mut next, corner, to, from, was);
                        }
                    }
                }
            }
        }
    }
}

/// `getCollapsedFace`.
fn collapsed(placed: &Placed) -> Option<Dir> {
    Dir::ALL.into_iter().find(|dir| placed.block.get(placed.own, "face") == Some(dir.name()))
}

/// `applyDeformation`.
fn push(host: &mut dyn ServerHost, placed: &mut Placed, corner: usize, by: u8, from: Dir, was: Option<Dir>) {
    let Special::Pushed(offsets) = placed.frame.special else { return };
    if bent::corners(offsets)[corner] == by {
        return;
    }
    let offsets = bent::with_corner(offsets, corner, by);
    let now = match by {
        0 if bent::corners(offsets) == [0; 4] => None,
        0 => was,
        _ => Some(from),
    };
    placed.change(host, |frame| frame.special = Special::Pushed(offsets));
    if now != was {
        placed.set_state(host, placed.block.with(placed.own, "face", now.map_or("none", Dir::name)));
    }
}

/// `TargetCalculator.computeTarget` and `vertexFromHit`: which corners a hit on a collapsible block moves.
pub fn corners_hit(host: &dyn Host, placed: &Placed, player: PlayerRef, side: Dir, at: [f64; 3]) -> Option<Hit> {
    let Special::Pushed(offsets) = placed.frame.special else { return None };
    let was = collapsed(placed);
    let hit = |from: Dir, at: [f64; 3]| Hit::Corners { from, was, corners: corners_at(from, at.map(|v| v - v.floor())) };
    let Some(face) = was else { return Some(hit(side, at)) };
    if side == face.opposite() {
        return None;
    }
    let by = bent::corners(offsets);
    if by.iter().all(|depth| *depth == by[0]) {
        return (side == face).then(|| hit(face, at));
    }
    let along = |dir: Dir| {
        let part = at[dir.axis()] - at[dir.axis()].floor();
        if dir.positive() { part } else { 1.0 - part }
    };
    if side != face {
        let ([one, two], towards) = edge_way(face, side);
        let depth = |corner: usize| f64::from(by[corner]) / 16.0;
        let height = 1.0 - (depth(one) + along(towards) * (depth(two) - depth(one)));
        if along(face) <= height {
            return None;
        }
    }
    let entity = player.entity();
    let eye = entity.eye_position(host)?;
    let look = entity.view_vector(host)?;
    let far = (0..3).map(|i| (at[i] - eye[i]).powi(2)).sum::<f64>().sqrt() + 1.0;
    let length = look.iter().map(|v| v * v).sum::<f64>().sqrt();
    let ray = look.map(|v| if length < 1.0e-5 { 0.0 } else { v / length } * far);
    let other = by[1].abs_diff(by[3]) > by[0].abs_diff(by[2]);
    let folded = other != placed.block.is(placed.own, "rot_split_line");
    let corner = |at: usize| corner_point(placed.pos, face, at, by[at]);
    let halves = if folded { [[1, 0, 3], [3, 2, 1]] } else { [[0, 3, 2], [2, 1, 0]] };
    halves.into_iter().find_map(|half| through(half.map(corner), eye, ray)).map(|at| hit(face, at))
}

/// The corners at the edge of `face` towards `edge`, and the way from the first to the second.
fn edge_way(face: Dir, edge: Dir) -> ([usize; 2], Dir) {
    let corners = bent::edge(face, edge);
    let [from, to] = corners.map(|corner| corner_point([0; 3], face, corner, 0));
    let axis = (0..3).find(|axis| from[*axis] != to[*axis]).expect("two different corners");
    (corners, Dir::on_axis(axis, to[axis] > from[axis]))
}

/// Where corner `corner` of side `face` is when it is pushed in by `by`.
fn corner_point(pos: [i32; 3], face: Dir, corner: usize, by: u8) -> [f64; 3] {
    let x = if corner >= 2 { 1.0 } else { 0.0 };
    let z = if corner == 1 || corner == 2 { 1.0 } else { 0.0 };
    let y = 1.0 - f64::from(by) / 16.0;
    let [px, py, pz] = pos.map(f64::from);
    match face {
        Dir::Down => [px + x, py + (1.0 - y), pz + (1.0 - z)],
        Dir::Up => [px + x, py + y, pz + z],
        Dir::North => [px + (1.0 - x), py + (1.0 - z), pz + (1.0 - y)],
        Dir::South => [px + x, py + (1.0 - z), pz + y],
        Dir::West => [px + (1.0 - y), py + (1.0 - z), pz + x],
        Dir::East => [px + y, py + (1.0 - z), pz + (1.0 - x)],
    }
}

/// `Triangle.clip`: where a ray goes through three corners.
fn through([a, b, c]: [[f64; 3]; 3], from: [f64; 3], ray: [f64; 3]) -> Option<[f64; 3]> {
    let minus = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| a[i] - b[i]) };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    // `Mth.equal` for numbers with this many digits.
    let nothing = |v: f64| v.abs() < f64::from(1.0e-5_f32);
    let (one, two) = (minus(b, a), minus(c, a));
    let across = cross(ray, two);
    let det = dot(one, across);
    if nothing(det) {
        return None;
    }
    let to = minus(from, a);
    let u = dot(to, across) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let over = cross(to, one);
    let v = dot(ray, over) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let far = dot(two, over) / det;
    (!nothing(far)).then(|| std::array::from_fn(|i| from[i] + ray[i] * far))
}

/// The corner nearest to a point of a side, or all four in its middle.
fn corners_at(face: Dir, at: [f64; 3]) -> [bool; 4] {
    let flat = match face.axis() {
        0 => [at[2], at[1]],
        1 => [at[0], at[2]],
        _ => [at[0], at[1]],
    };
    let [a, b] = flat.map(|v| ((v - 0.5) * 4.0).abs());
    if a <= 1.0 && b <= 1.0 && b <= 1.0 - a {
        return [true; 4];
    }
    let corner = if face.axis() == 1 {
        match ((flat[1] < 0.5) == (face == Dir::Up), flat[0] < 0.5) {
            (true, true) => 0,
            (true, false) => 3,
            (false, true) => 1,
            (false, false) => 2,
        }
    } else {
        match (flat[1] < 0.5, (flat[0] < 0.5) == matches!(face, Dir::South | Dir::West)) {
            (true, true) => 1,
            (true, false) => 2,
            (false, true) => 0,
            (false, false) => 3,
        }
    };
    std::array::from_fn(|at| at == corner)
}

/// The items that are tools (`FramedToolItem`), and what other mods' blocks can ask of them.
const TOOLS: [(&str, Option<&str>); 8] = [
    (HAMMER, Some("wrench_empty")),
    (WRENCH, Some("wrench_rotate")),
    (BLUEPRINT, None),
    (KEY, None),
    ("framedblocks:framed_screwdriver", Some("wrench_configure")),
    ("framedblocks:framed_axe", None),
    ("framedblocks:camo_applicator", None),
    ("framedblocks:paint_roller", None),
];
pub const BLUEPRINT: &str = "framedblocks:framed_blueprint";

struct Tool(Option<&'static str>);
struct Wrench;
struct Axe;
struct PhantomPaste;

pub fn register(registrar: &mut dyn Registrar) {
    for (id, ability) in TOOLS {
        let key = registrar.item_key(id);
        registrar.item_part(key, Tool(ability));
    }
    let key = registrar.item_key(WRENCH);
    registrar.item_part(key, Wrench);
    let key = registrar.item_key("framedblocks:framed_axe");
    registrar.item_part(key, Axe);
    let key = registrar.item_key("framedblocks:phantom_paste");
    registrar.item_part(key, PhantomPaste);
}

/// `doesSneakBypassUse`: whether a sneaking player who holds nothing but these still uses the block they click.
pub fn sneaks_past(host: &dyn Host, player: PlayerRef) -> bool {
    let Some(living) = host.living(player.entity()) else { return false };
    let passes = |stack: &ItemStack| stack.count() == 0 || TOOLS.iter().any(|(id, _)| *id != BLUEPRINT && is(host, stack, id));
    let held = [Hand::Main, Hand::Off].map(|hand| living.hand_item(host, hand));
    held.iter().any(Option::is_some) && held.iter().flatten().all(passes)
}

pub fn colored(text: Text, color: &str) -> Text {
    let mut style = TextStyle::default();
    style.color = Some(color.into());
    text.with_style(style)
}

/// The host of either side, to look things up with.
pub fn reads<'a>(host: &'a HostSide<'_>) -> &'a dyn Host {
    match host {
        HostSide::Client(host) => &**host,
        HostSide::Server(host) => &**host,
    }
}

/// The server's answer to a click in the air that did something. In single player nobody else swings the arm.
pub fn swings(host: &dyn Host, player: u128) -> InteractionResult {
    let own = host.player(player).is_some_and(|player| player.is_singleplayer_owner(host));
    if own { InteractionResult::SuccessServer } else { InteractionResult::Success }
}

pub fn italic(text: Text) -> Text {
    let mut style = TextStyle::default();
    style.italic = Some(true);
    text.with_style(style)
}

pub fn line(event: &mut TooltipEvent<'_>, text: Text) {
    event.lines.push((text, 0xFFFF_FFFF));
}

#[mod_api::horizon_part]
impl ItemPart for Tool {
    fn can_perform_action(&self, _: &dyn Host, event: &mut CanPerformActionEvent<'_>) {
        event.can_perform |= self.0 == Some(event.ability);
    }

    /// It stays in the crafting grid as it is.
    fn crafting_remainder(&self, _: &dyn Host, event: &mut CraftingRemainderEvent<'_>) {
        let mut rest = event.stack.clone();
        if rest.set_count(1).is_ok() {
            *event.remainder = Some(rest);
        }
    }
}

#[mod_api::horizon_part]
impl ItemPart for Wrench {
    /// Sneaking, a click in the air changes the way it turns.
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let player = reads(&host).player(event.player)?;
        if player.entity().is_shift_key_down(reads(&host)) != Some(true) {
            return None;
        }
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let mut stack = event.stack.clone();
        if stack.get(&Second).unwrap_or(false) {
            stack.remove(&Second);
        } else {
            let _ = stack.set(&Second, true);
        }
        if let Some(living) = host.living(player.entity())
            && let Err(error) = living.set_hand_item(host, event.hand, Some(stack))
        {
            say!("[{}] couldn't change a wrench: {error:?}", crate::ID);
        }
        Some(swings(host, event.player))
    }

    fn tooltip(&self, _: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let mode = if event.stack.get(&Second).unwrap_or(false) { "secondary" } else { "primary" };
        let mode = Text::translate(format!("desc.framedblocks.framed_wrench.mode.{mode}"), vec![]);
        line(event, Text::translate("label.framedblocks.framed_wrench.mode", vec![mode]));
        line(event, italic(Text::translate("label.framedblocks.framed_wrench.mode.toggle", vec![])));
    }
}

#[mod_api::horizon_part]
impl ItemPart for Axe {
    fn tooltip(&self, _: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        line(event, italic(Text::translate("desc.framedblocks.framed_axe.retain_camo", vec![])));
    }
}

#[mod_api::horizon_part]
impl ItemPart for PhantomPaste {
    fn tooltip(&self, _: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        if !settings::server().intangibility {
            let mut style = TextStyle::default();
            // `CommonColors.SOFT_RED`
            style.color = Some("#DF5050".into());
            line(event, Text::translate("msg.framedblocks.feature.intangibility.disabled", vec![]).with_style(style));
        }
    }
}
