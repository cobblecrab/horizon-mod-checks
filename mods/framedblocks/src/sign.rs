//! What is written on the four framed signs: the original's `FramedSignBlockEntity`, `FramedSignRenderer` and `FramedHangingSignRenderer`.
//! The game's own signs do the rest of it: `src/game/sign.rs` lets them, and `sign_screen.rs` is where a player writes.
use crate::entity::block_of;
use crate::sign_screen;
use crate::tables::{Block, State};

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use mod_api::{
    BlockClick, BlockEntityOnLoadEvent, BlockEntityPart, BlockEntityRenderBoundingBoxEvent, BlockEntitySubmitEvent, BlockState, ClientHost, Compound, Hand, Host, HostSide, InteractionResult, ItemStack,
    LevelRef, PayloadCodec, PayloadId, PlayerRef, Registrar, ServerHost, Tag, Text, ToClient, ToServer,
};

pub const NORMAL: &str = "framedblocks:framed_sign";
pub const HANGING: &str = "framedblocks:framed_hanging_sign";
const FRONT: &str = "front_text";
const BACK: &str = "back_text";
const WAXED: &str = "is_waxed";
const RUNS: &str = "allow_op_features";
/// What a player's own game has to know of them.
pub const SEEN: [&str; 3] = [FRONT, BACK, WAXED];
/// What a line keeps when something else is written on it: `Style.CODEC`.
const STYLE: [&str; 11] =
    ["color", "bold", "italic", "underlined", "strikethrough", "obfuscated", "click_event", "hover_event", "insertion", "font", "shadow_color"];
/// `DyeColor.getTextColor`.
const COLORS: [(&str, u32); 16] = [
    ("white", 0xFF_FFFF),
    ("orange", 0xFF_681F),
    ("magenta", 0xFF_00FF),
    ("light_blue", 0x9A_C0CD),
    ("yellow", 0xFF_FF00),
    ("lime", 0xBF_FF00),
    ("pink", 0xFF_69B4),
    ("gray", 0x80_8080),
    ("light_gray", 0xD3_D3D3),
    ("cyan", 0x00_FFFF),
    ("purple", 0xA0_20F0),
    ("blue", 0x00_00FF),
    ("brown", 0x8B_4513),
    ("green", 0x00_FF00),
    ("red", 0xFF_0000),
    ("black", 0x00_0000),
];
/// How far from the player's reach a sign may be while they write on it.
const FARTHER: f64 = 4.0;

/// Whether the block entity `kind` is one of the hanging signs. `None`: it is no sign of ours.
pub fn hanging(kind: &str) -> Option<bool> {
    match kind {
        NORMAL => Some(false),
        HANGING => Some(true),
        _ => None,
    }
}

/// How a sign stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub hanging: bool,
    pub wall: bool,
    /// `SignBlock.getYRotationDegrees`.
    pub turned: f32,
}

impl Form {
    pub fn of(block: &Block, own: State) -> Option<Self> {
        let (hanging, wall) = match block.id {
            NORMAL => (false, false),
            "framedblocks:framed_wall_sign" => (false, true),
            HANGING => (true, false),
            "framedblocks:framed_wall_hanging_sign" => (true, true),
            _ => return None,
        };
        let turned = if wall {
            match block.get(own, "facing")? {
                "west" => 90.0,
                "north" => 180.0,
                "east" => 270.0,
                _ => 0.0,
            }
        } else {
            block.get(own, "rotation")?.parse::<f32>().ok()? * 22.5
        };
        Some(Self { hanging, wall, turned })
    }

    /// How high a line is, and how wide it may be.
    pub fn line(self) -> [i32; 2] {
        if self.hanging { [9, 60] } else { [10, 90] }
    }
}

pub fn form(host: &dyn Host, state: BlockState) -> Option<Form> {
    let (block, own) = block_of(host, state)?;
    Form::of(block, own)
}

/// One side of a sign: `SignText`.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub lines: [Tag; 4],
    color: usize,
    pub glows: bool,
}

impl Default for Side {
    fn default() -> Self {
        Self { lines: std::array::from_fn(|_| Tag::String("".into())), color: 15, glows: false }
    }
}

fn number(tag: Option<&Tag>) -> bool {
    match tag {
        Some(Tag::Byte(v)) => *v != 0,
        Some(Tag::Short(v)) => *v != 0,
        Some(Tag::Int(v)) => *v != 0,
        _ => false,
    }
}

impl Side {
    pub fn of(saved: &Compound, front: bool) -> Self {
        let mut side = Self::default();
        let Some(Tag::Compound(tag)) = saved.get(&if front { FRONT } else { BACK }.into()) else { return side };
        if let Some(Tag::List(lines)) = tag.get(&"messages".into()) {
            for (line, saved) in side.lines.iter_mut().zip(lines.iter()) {
                *line = saved.clone();
            }
        }
        if let Some(Tag::String(name)) = tag.get(&"color".into()) {
            let name = name.to_string_lossy();
            side.color = COLORS.iter().position(|(known, _)| **known == *name).unwrap_or(side.color);
        }
        side.glows = number(tag.get(&"has_glowing_text".into()));
        side
    }

    /// The colour the letters have, and the one around them when they glow: `AbstractSignRenderer.getDarkColor`.
    pub fn colors(&self) -> [u32; 2] {
        let color = COLORS[self.color].1;
        let dark = if color == 0 && self.glows {
            0xF0_EBCC
        } else {
            [16, 8, 0].into_iter().fold(0, |dark, by| dark | ((f64::from(color >> by & 0xFF) * 0.4) as u32) << by)
        };
        [if self.glows { color } else { dark }, dark]
    }

    fn is_empty(&self) -> bool {
        self.lines.iter().all(|line| matches!(line, Tag::String(text) if text.to_string_lossy().is_empty()))
    }
}

/// `Component.literal(text).setStyle(style)`, with the style of the line that was there: `SignBlockEntity.setMessages`.
fn written(text: &str, before: &Tag) -> Tag {
    let first = match before {
        Tag::List(parts) => parts.first(),
        one => Some(one),
    };
    let mut line: Compound = match first {
        Some(Tag::Compound(first)) => STYLE.into_iter().filter_map(|key| Some((key.into(), first.get(&key.into())?.clone()))).collect(),
        _ => Compound::new(),
    };
    if line.is_empty() {
        return Tag::String(text.into());
    }
    line.insert("text".into(), Tag::String(text.into()));
    Tag::Compound(line)
}

/// What is saved of a sign after `lines` were written on one side of it.
fn with_lines(mut saved: Compound, front: bool, lines: &[String; 4]) -> Compound {
    let side = Side::of(&saved, front);
    let key = if front { FRONT } else { BACK };
    let mut tag = match saved.get(&key.into()) {
        Some(Tag::Compound(tag)) => tag.clone(),
        _ => Compound::new(),
    };
    let messages = lines.iter().zip(&side.lines).map(|(text, before)| written(text, before)).collect();
    tag.insert("messages".into(), Tag::List(messages));
    tag.remove(&"filtered_messages".into());
    tag.entry("color".into()).or_insert_with(|| Tag::String("black".into()));
    tag.entry("has_glowing_text".into()).or_insert(Tag::Byte(0));
    saved.insert(key.into(), Tag::Compound(tag));
    complete(&mut saved);
    saved
}

/// Puts in what the original always saves of a sign, where it isn't there.
pub fn complete(saved: &mut Compound) {
    for key in [FRONT, BACK] {
        let Some(Tag::Compound(side)) = saved.get_mut(&key.into()) else {
            saved.insert(key.into(), empty());
            continue;
        };
        if let Tag::Compound(all) = empty() {
            for (name, value) in all {
                side.entry(name).or_insert(value);
            }
        }
    }
    saved.entry(WAXED.into()).or_insert(Tag::Byte(0));
}

fn empty() -> Tag {
    let lines = Side::default().lines.to_vec();
    Tag::Compound(Compound::from_iter([
        ("messages".into(), Tag::List(lines)),
        ("color".into(), Tag::String("black".into())),
        ("has_glowing_text".into(), Tag::Byte(0)),
    ]))
}

/// `StringUtil.stripColor`: a formatting code is a paragraph sign and what comes after it.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{A7}' && chars.peek().is_some_and(|next| "0123456789abcdefklmnor".contains(next.to_ascii_lowercase())) {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// Tells a player's game to open the window: `ClientboundOpenSignScreenPayload`.
#[derive(PayloadCodec, Clone, Copy, Debug, PartialEq)]
pub struct Open {
    x: i32,
    y: i32,
    z: i32,
    front: bool,
}

/// What the player wrote, sent when the window closes.
#[derive(PayloadCodec, Clone, Debug, PartialEq)]
pub struct Written {
    x: i32,
    y: i32,
    z: i32,
    front: bool,
    lines: Vec<String>,
}

static OPENS: OnceLock<ToClient<Open>> = OnceLock::new();
static WRITES: OnceLock<ToServer<Written>> = OnceLock::new();

/// Who may write on which sign: `SignBlockEntity.playerWhoMayEdit`. It isn't saved.
static EDITORS: Mutex<Vec<(LevelRef, [i32; 3], u128)>> = Mutex::new(Vec::new());

fn editors() -> MutexGuard<'static, Vec<(LevelRef, [i32; 3], u128)>> {
    EDITORS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn editor(level: LevelRef, pos: [i32; 3]) -> Option<u128> {
    editors().iter().find(|(at, there, _)| *at == level && *there == pos).map(|(.., who)| *who)
}

fn forget(level: LevelRef, pos: [i32; 3]) {
    editors().retain(|(at, there, _)| *at != level || *there != pos);
}

/// `SignBlockEntity.playerIsTooFarAwayToEdit`.
pub fn near(host: &dyn Host, player: PlayerRef, pos: [i32; 3]) -> bool {
    let reach = || {
        let entity = player.entity();
        let eye = entity.eye_position(host)?;
        let reach = host.living(entity)?.attribute_value(host, "minecraft:block_interaction_range")? + FARTHER;
        let away = |axis: usize| (f64::from(pos[axis]) - eye[axis]).max(eye[axis] - f64::from(pos[axis] + 1)).max(0.0);
        Some((0..3).map(|axis| away(axis).powi(2)).sum::<f64>() < reach * reach)
    };
    reach().unwrap_or(false)
}

pub fn clear() {
    editors().clear();
}

/// Every tick of the server: who left it writes on nothing.
pub fn on_server(host: &dyn Host) {
    let held = editors().clone();
    for (level, pos, who) in held {
        if host.player(who).is_none() {
            forget(level, pos);
        }
    }
}

/// Every tick of a level, or of the region that has a part of it: a sign is only somebody's as long as they are near it.
pub fn on_level(host: &dyn Host, here: LevelRef) {
    let held = editors().clone();
    for (level, pos, who) in held {
        if host.player(who).is_some_and(|player| crate::ticks_here(host, player, here) && (level != here || !near(host, player, pos))) {
            forget(level, pos);
        }
    }
}

/// `openTextEdit`.
pub fn open(host: &mut dyn ServerHost, player: PlayerRef, pos: [i32; 3], front: bool) {
    let Some(level) = player.entity().level(host) else { return };
    forget(level, pos);
    editors().push((level, pos, player.uuid()));
    let [x, y, z] = pos;
    if let Some(Err(error)) = OPENS.get().map(|to| to.send(host, player, &Open { x, y, z, front })) {
        say!("[{}] couldn't open a sign: {error:?}", crate::ID);
    }
}

/// After a sign was put down: `SignItem.updateCustomBlockEntityTag`. One that brings its text along isn't opened.
pub fn placed(host: &mut dyn ServerHost, player: PlayerRef, pos: [i32; 3], stack: Option<&ItemStack>) {
    let level = player.entity().level(host);
    let is_sign = level.and_then(|level| level.block_state(host, pos)).is_some_and(|state| form(host, state).is_some());
    let brings = stack.is_some_and(|stack| stack.components().is_some_and(|parts| parts.as_nbt().contains_key(&"minecraft:block_entity_data".into())));
    if is_sign && !brings {
        open(host, player, pos, true);
    }
}

/// `SignBlockEntity.updateSignText`.
fn write(host: &mut dyn ServerHost, player: PlayerRef, Written { x, y, z, front, lines }: Written) -> Option<()> {
    let pos = [x, y, z];
    let level = player.entity().level(host)?;
    let lines: [String; 4] = lines.iter().map(|line| plain(line)).collect::<Vec<_>>().try_into().ok()?;
    form(host, level.block_state(host, pos)?)?;
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(host)?;
    if number(saved.get(&WAXED.into())) || editor(level, pos) != Some(player.uuid()) {
        say!("[{}] a player tried to write on a sign that isn't theirs", crate::ID);
        return None;
    }
    forget(level, pos);
    let _ = entity.replace_data(host, with_lines(saved, front, &lines));
    Some(())
}

/// What the game's own sign did to one of ours is kept: the text, the wax, and whether it may run commands.
pub fn keep(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], now: Vec<(&'static str, Tag)>) {
    let Some(entity) = host.block_entity(level, pos) else { return };
    let Some(mut saved) = entity.data(host) else { return };
    saved.remove(&RUNS.into());
    for (key, value) in now {
        saved.insert(key.into(), value);
    }
    let _ = entity.replace_data(host, saved);
}

/// The player's own game: a click on a sign is always used up, so what's in the hand isn't put down. `SignBlock.useItemOn`.
pub fn predict(host: &dyn ClientHost, click: &BlockClick<'_>) -> Option<InteractionResult> {
    let level = host.player(click.player)?.entity().level(host)?;
    let form = form(host, level.block_state(host, click.pos)?)?;
    let item = click.stack.map(|stack| stack.item().id(host)).unwrap_or_default();
    if form.hanging && click.hand == Hand::Main && item.ends_with("hanging_sign") {
        // `shouldTryToChainAnotherHangingSign`: another one goes under it, or beside it on a wall.
        let along = match form.turned {
            90.0 | 270.0 => 0,
            _ => 2,
        };
        let face = click.hit.face;
        let free = if form.wall { face[along] == 0 } else { face[1] < 0 };
        if free {
            return None;
        }
    }
    let applies = item.ends_with("_dye") || ["minecraft:honeycomb", "minecraft:ink_sac", "minecraft:glow_ink_sac"].contains(&item.as_str());
    let waxed = host.block_entity(level, click.pos).and_then(|entity| entity.data(host)).is_some_and(|saved| number(saved.get(&WAXED.into())));
    Some(if applies || waxed { InteractionResult::Success } else { InteractionResult::Consume })
}

pub fn register(registrar: &mut dyn Registrar) {
    let mut payloads = registrar.payload_handlers();
    let said = |error: &dyn std::fmt::Debug| format!("{error:?}");
    let mut messages = payloads.registrar(crate::ID);
    let opens = messages.play_to_client_typed::<Open>(PayloadId(format!("{}:open_sign_screen", crate::ID)), |Open { x, y, z, front }, _| {
        sign_screen::ask([x, y, z], front);
        Ok(())
    });
    let writes = messages.play_to_server_typed::<Written>(PayloadId(format!("{}:sign_text", crate::ID)), move |written, cx| {
        let player = cx.player().map_err(|e| said(&e))?;
        write(cx.server_host().map_err(|e| said(&e))?, player, written);
        Ok(())
    });
    let _ = OPENS.set(opens);
    let _ = WRITES.set(writes);
}

pub fn send(host: &mut dyn ClientHost, [x, y, z]: [i32; 3], front: bool, lines: [String; 4]) {
    let written = Written { x, y, z, front, lines: lines.to_vec() };
    if let Some(Err(error)) = WRITES.get().map(|to| to.send(host, &written)) {
        say!("[{}] the server didn't get the text of a sign: {error:?}", crate::ID);
    }
}

/// A side as it is drawn: every line that has something on it, and where it begins.
struct Drawn {
    of: Side,
    wide: i32,
    lines: Vec<(usize, Text, f32)>,
}

/// The sides that were drawn, by place: splitting and measuring the letters takes longer than looking whether they are the same.
static DRAWN: Mutex<Option<HashMap<([i32; 3], bool), Arc<Drawn>>>> = Mutex::new(None);

pub fn hide(pos: [i32; 3]) {
    if let Some(drawn) = DRAWN.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        drawn.remove(&(pos, true));
        drawn.remove(&(pos, false));
    }
}

pub fn hide_all() {
    all_seen().clear();
    *DRAWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn drawn(host: &dyn ClientHost, pos: [i32; 3], front: bool, side: Side, wide: i32) -> Arc<Drawn> {
    let mut known = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
    let known = known.get_or_insert_with(HashMap::new);
    if let Some(drawn) = known.get(&(pos, front)).filter(|drawn| drawn.of == side && drawn.wide == wide) {
        return Arc::clone(drawn);
    }
    let line = |(at, line): (usize, &Tag)| {
        let text = host.text_from_nbt(line).ok()??;
        let text = host.text_split(&text, wide).ok()?.into_iter().next()?;
        let long = host.text_width(&text).ok()?;
        (long > 0).then_some((at, text, (-long / 2) as f32))
    };
    let lines = side.lines.iter().enumerate().filter_map(line).collect();
    let drawn = Arc::new(Drawn { of: side, wide, lines });
    known.insert((pos, front), Arc::clone(&drawn));
    drawn
}

/// `isOutlineVisible`: the edge around glowing letters is only drawn from near by, but always around black ones.
fn edged(host: &dyn ClientHost, pos: [i32; 3], color: u32) -> bool {
    let near = || {
        let eye = host.camera()?.position;
        Some((0..3).map(|axis| (eye[axis] - f64::from(pos[axis]) - 0.5).powi(2)).sum::<f64>() < 256.0)
    };
    color == 0 || near().unwrap_or(false)
}

/// Where a player sees a framed sign: `src/mixins/signs_drawn.rs` has their words drawn.
static NEAR: Mutex<BTreeSet<[i32; 3]>> = Mutex::new(BTreeSet::new());

fn all_seen() -> MutexGuard<'static, BTreeSet<[i32; 3]>> {
    NEAR.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn seen() -> Vec<[i32; 3]> {
    all_seen().iter().copied().collect()
}

/// There is no framed sign any more.
pub fn gone(pos: [i32; 3]) {
    all_seen().remove(&pos);
}

/// Whether that is the name of a framed sign.
pub fn is_one(name: &str) -> bool {
    [NORMAL, "framedblocks:framed_wall_sign", HANGING, "framedblocks:framed_wall_hanging_sign"].contains(&name)
}

/// What is written on a sign.
pub struct Letters;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Letters {}

#[mod_api::horizon_part]
impl BlockEntityPart for Letters {
    fn block_entity_on_load(&self, host: HostSide, event: &mut BlockEntityOnLoadEvent) {
        if let HostSide::Client(_) = host {
            all_seen().insert(event.pos);
        }
    }

    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let Some(form) = form(host, event.state) else { return };
        let [high, wide] = form.line();
        let pos = event.pos;
        let saved = &event.entity.nbt;
        for front in [true, false] {
            let side = sign_screen::typed(pos, front, Side::of(saved, front));
            if side.is_empty() {
                continue;
            }
            let glows = side.glows;
            let [color, dark] = side.colors();
            let side = drawn(host, pos, front, side, wide);
            if side.lines.is_empty() {
                continue;
            }
            let outline = (glows && edged(host, pos, color)).then_some(dark);
            let draw = &mut *event.draw;
            draw.push();
            // Turns by the middle of the sign, then where the letters begin.
            let (middle, wall, text, scale) = if form.hanging {
                ([0.5, 0.9375, 0.5], [0.0, -0.3125, 0.0], [0.1 / 16.0, -5.12 / 16.0, 1.024 / 16.0], 0.9)
            } else if form.wall {
                ([0.5, 0.5, 0.5], [0.0, -0.3125, -0.4375], [0.0, 5.35 / 16.0, 1.024 / 16.0], 2.0 / 3.0)
            } else {
                ([0.5, 0.5, 0.5], [0.0; 3], [0.0, 5.6 / 16.0, 1.024 / 16.0], 2.0 / 3.0)
            };
            draw.translate(middle);
            draw.rotate_about([0.0, 1.0, 0.0], -form.turned, [0.0; 3]);
            draw.translate(wall);
            if !front {
                draw.rotate_about([0.0, 1.0, 0.0], 180.0, [0.0; 3]);
            }
            draw.translate(text);
            let scale = scale / 64.0;
            draw.scale([scale, -scale, scale]);
            for (at, text, x) in &side.lines {
                let y = (*at as i32 * high - 2 * high) as f32;
                let _ = draw.text(text, [*x, y], color, glows, outline);
            }
            draw.pop();
        }
    }

    fn block_entity_render_bounding_box(&self, host: &dyn ClientHost, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
        let standing = form(host, event.state).is_some_and(|form| !form.hanging && !form.wall);
        *event.bounds = if standing { [0.0, 0.0, 0.0, 1.0, 1.125, 1.0] } else { [0.0, 0.0, 0.0, 1.0, 1.0, 1.0] };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_keeps_its_style() {
        assert_eq!(written("a", &Tag::String("b".into())), Tag::String("a".into()));
        let red = Tag::Compound(Compound::from_iter([("color".into(), Tag::String("red".into())), ("translate".into(), Tag::String("x".into()))]));
        let want = Tag::Compound(Compound::from_iter([("color".into(), Tag::String("red".into())), ("text".into(), Tag::String("a".into()))]));
        assert_eq!(written("a", &red), want);
        assert_eq!(written("a", &Tag::List(vec![red, Tag::String("c".into())])), want);
    }

    #[test]
    fn writing_changes_one_side() {
        let lines = ["1", "", "3", "4"].map(str::to_owned);
        let saved = with_lines(Compound::new(), false, &lines);
        assert_eq!(Side::of(&saved, true), Side::default());
        assert_eq!(Side::of(&saved, false).lines[2], Tag::String("3".into()));
        assert!(!number(saved.get(&WAXED.into())));
    }

    #[test]
    fn formatting_codes_go() {
        assert_eq!(plain("a\u{A7}4b\u{A7}zc\u{A7}"), "ab\u{A7}zc\u{A7}");
    }

    #[test]
    fn the_colors_of_the_letters() {
        let side = |color, glows| Side { color, glows, ..Side::default() }.colors();
        assert_eq!(side(0, false), [0x66_6666; 2]);
        assert_eq!(side(14, true), [0xFF_0000, 0x66_0000]);
        assert_eq!(side(15, true), [0, 0xF0_EBCC]);
    }
}
