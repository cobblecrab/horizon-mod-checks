//! The small sign beside the crosshair that says what the tool in the hand would change about the block the player looks at, and what
//! it is now. The original's `BlockInteractOverlayLayer` and its eleven signs.
use crate::cut::Dir;
use crate::entity::{Placed, block_of, turned};
use crate::frame::Special;
use crate::saw_screen::tooltip_box;
use crate::settings::{self, Set};
use crate::tables::{Block, State};
use crate::tools::colored;

use mod_api::client::hud_layout::GuiDraw;
use mod_api::prelude::*;
use mod_api::{ClientHost, CrosshairTarget, GuiLayer, GuiLayerPlacement, Hand, Identifier, Text};

const LAYER: &str = "framedblocks:block_interact";
const KEY: &str = "framed_key";
const HAMMER: &str = "framed_hammer";
const WRENCH: &str = "framed_wrench";
const SCREWDRIVER: &str = "framed_screwdriver";
const REINFORCEMENT: &str = "framed_reinforcement";

/// `OverlayDisplayMode`.
const ICON: i32 = 1;
const SNEAKING: i32 = 2;
const ALWAYS: i32 = 3;

/// Between the crosshair and the sign, around the words, and between two lines.
const MARGIN: i32 = 20;
const AROUND: i32 = 10;
const LINE: i32 = 12;

/// A part of a picture.
#[derive(Clone, Copy)]
struct Picture {
    file: &'static str,
    from: [i32; 2],
    size: [i32; 2],
    whole: [i32; 2],
}

/// One of the two halves of a picture, or of the four quarters of the slopes' one.
const fn part(file: &'static str, at: i32, size: [i32; 2], parts: i32) -> Picture {
    Picture { file, from: [at * size[0], 0], size, whole: [parts * size[0], size[1]] }
}

const FRAME: &str = "framedblocks:textures/overlay/frame_background_symbols.png";
const WINDOW: &str = "framedblocks:textures/overlay/one_way_window_symbols.png";
const LEATHER: Picture = part("minecraft:textures/item/leather.png", 0, [16, 16], 1);
const EYE: Picture = part("minecraft:textures/item/ender_eye.png", 0, [16, 16], 1);

/// What a sign shows.
struct Shown {
    picture: Picture,
    /// On top of the picture, and how far from its corner.
    over: Vec<(Picture, i32)>,
    /// Below the middle of the picture.
    letter: Option<Text>,
    lines: Vec<Text>,
    /// Every line it may have: the widest says how wide it is.
    all: Vec<Text>,
}

impl Shown {
    fn new(file: &'static str, size: [i32; 2], on: bool, lines: [Vec<Text>; 2]) -> Self {
        let all = lines.iter().flatten().cloned().collect();
        let [off_lines, on_lines] = lines;
        Self { picture: part(file, i32::from(on), size, 2), over: Vec::new(), letter: None, lines: if on { on_lines } else { off_lines }, all }
    }
}

struct Target<'a> {
    host: &'a dyn ClientHost,
    pos: [i32; 3],
    hit: mod_api::BlockHit,
    block: &'static Block,
    own: State,
}

impl Target<'_> {
    fn has(&self, property: &str) -> bool {
        self.block.property(property).is_some()
    }

    fn is(&self, property: &str) -> bool {
        self.block.is(self.own, property)
    }

    fn placed(&self) -> Option<Placed> {
        Placed::at(self.host, self.host.local_player()?.entity().level(self.host)?, self.pos)
    }
}

type Sign = (Set, &'static str, fn(&Target<'_>) -> Option<Shown>);

/// In the original's order: the first that fits is shown.
const SIGNS: [Sign; 11] = [
    (Set::LockSign, KEY, lock),
    (Set::WaterSign, HAMMER, water),
    (Set::SlopeSign, WRENCH, slope),
    (Set::ReinforcedSign, REINFORCEMENT, reinforced),
    (Set::PrismSign, HAMMER, prism),
    (Set::SplitSign, WRENCH, split),
    (Set::WindowSign, WRENCH, window),
    (Set::FrameSign, HAMMER, frame),
    (Set::TurnedSign, SCREWDRIVER, camo),
    (Set::TrapdoorSign, HAMMER, trapdoor),
    (Set::CopycatSign, WRENCH, copycat),
];

fn say(key: &str) -> Text {
    say_with(key, vec![])
}

fn say_with(key: &str, with: Vec<Text>) -> Text {
    let kind = if key.ends_with(".switch") || key.starts_with("lock_state.") { "msg" } else { "tooltip" };
    Text::translate(format!("{kind}.framedblocks.{key}"), with)
}

fn lock(target: &Target<'_>) -> Option<Shown> {
    let line = |word, color| vec![say_with("lock_state", vec![colored(say(word), color)])];
    let lines = [line("lock_state.unlocked", "green"), line("lock_state.locked", "red")];
    target.has("locked").then(|| Shown::new("framedblocks:textures/overlay/state_lock_symbols.png", [22, 22], target.is("locked"), lines))
}

fn water(target: &Target<'_>) -> Option<Shown> {
    let lines = [
        vec![say("is_waterloggable.false"), say("make_waterloggable.true")],
        vec![say("is_waterloggable.true"), say("make_waterloggable.false")],
    ];
    let plate = target.block.id.ends_with("_pressure_plate");
    plate.then(|| Shown::new("framedblocks:textures/overlay/waterloggable_symbols.png", [20, 20], target.has("waterlogged"), lines))
}

/// `SlopeToggleBlock.getSlopeOrientation`: whether the slope goes from side to side.
pub fn slope_lies(block: &Block, own: State) -> bool {
    match block.id {
        "framedblocks:framed_vertical_half_slope" | "framedblocks:framed_vertical_double_half_slope" => true,
        "framedblocks:framed_slope_edge_panel" => matches!(block.get(own, "rotation"), Some("left" | "right")),
        "framedblocks:framed_slope"
        | "framedblocks:framed_double_slope"
        | "framedblocks:framed_divided_slope"
        | "framedblocks:framed_slope_edge"
        | "framedblocks:framed_elevated_slope_edge"
        | "framedblocks:framed_elevated_double_slope_edge"
        | "framedblocks:framed_stacked_slope_edge" => block.get(own, "type") == Some("horizontal"),
        _ => false,
    }
}

fn slope(target: &Target<'_>) -> Option<Shown> {
    let lines = |is: &str, may: &str, [one, two]: [&str; 2]| {
        [[one, two], [two, one]].map(|[now, then]| vec![say_with(is, vec![say(now)]), say_with(may, vec![say(then)])])
    };
    let standing = lines("alt_slope", "alt_slope.toggle", ["alt_slope.vertical.horizontal", "alt_slope.vertical.vertical"]);
    let lying = lines("alt_slope.alt", "alt_slope.alt.toggle", ["alt_slope.horizontal.front", "alt_slope.horizontal.side"]);
    if !target.has("alt_slope") {
        return None;
    }
    let all = standing.iter().chain(&lying).flatten().cloned().collect();
    let (lies, on) = (slope_lies(target.block, target.own), target.is("alt_slope"));
    let picture = part("framedblocks:textures/overlay/alt_slope_symbols.png", 2 * i32::from(lies) + i32::from(on), [20, 40], 4);
    Some(Shown { picture, over: Vec::new(), letter: None, lines: if lies { lying } else { standing }[usize::from(on)].clone(), all })
}

fn reinforced(target: &Target<'_>) -> Option<Shown> {
    let line = |word, color| vec![say_with("reinforce_state", vec![colored(say(word), color)])];
    let lines = [line("reinforce_state.false", "red"), line("reinforce_state.true", "green")];
    let on = target.placed().is_some_and(|placed| placed.frame.reinforced);
    Some(Shown::new("framedblocks:textures/overlay/reinforcement_symbols.png", [22, 22], on, lines))
}

fn prism(target: &Target<'_>) -> Option<Shown> {
    let lines = ["prism_offset.false", "prism_offset.true"].map(|now| vec![say(now), say("prism_offset.switch")]);
    target.has("offset").then(|| Shown::new("framedblocks:textures/overlay/prism_offset_symbols.png", [19, 19], target.is("offset"), lines))
}

fn split(target: &Target<'_>) -> Option<Shown> {
    let lines = ["split_line.false", "split_line.true"].map(|now| vec![say(now), say("split_line.switch")]);
    let on = target.is("rot_split_line");
    (target.block.id == "framedblocks:framed_collapsible_block")
        .then(|| Shown::new("framedblocks:textures/overlay/split_line_symbols.png", [20, 20], on, lines))
}

fn window(target: &Target<'_>) -> Option<Shown> {
    if target.block.id != "framedblocks:framed_one_way_window" {
        return None;
    }
    let owner = || Some(target.placed()?.frame.special == Special::Owned(Some(target.host.local_player()?.uuid())));
    if settings::server().windows_have_owners && owner() != Some(true) {
        return None;
    }
    let now = |face: &str| say_with("one_way_window.curr_face", vec![colored(say(&format!("one_way_window.face.{face}")), "gold")]);
    let then = |side: Dir| say_with("one_way_window.set_face", vec![colored(say(&format!("one_way_window.dir.{}", side.name())), "gold")]);
    let clear = say("one_way_window.clear_face");
    let face = target.block.get(target.own, "face")?;
    let side = Dir::ALL.into_iter().find(|dir| dir.normal() == target.hit.face)?;
    let mut all = vec![clear.clone(), now("none")];
    all.extend(Dir::ALL.into_iter().flat_map(|dir| [now(dir.name()), then(dir)]));
    let mut over = vec![(EYE, 3)];
    if face == "none" {
        over.push((Picture { file: WINDOW, from: [22, 0], size: [15, 15], whole: [37, 38] }, 4));
    }
    Some(Shown {
        picture: Picture { file: WINDOW, from: [0, 0], size: [22, 38], whole: [37, 38] },
        over,
        letter: Some(say(&format!("one_way_window.face_abbr.{face}"))),
        lines: vec![now(face), then(side), clear],
        all,
    })
}

fn frame(target: &Target<'_>) -> Option<Shown> {
    if !matches!(target.block.id, "framedblocks:framed_item_frame" | "framedblocks:framed_glowing_item_frame") {
        return None;
    }
    let (camo, leather) = (vec![say("frame_bg.use_camo"), say("frame_bg.set_leather")], vec![say("frame_bg.use_leather"), say("frame_bg.set_camo")]);
    let all = camo.iter().chain(&leather).cloned().collect();
    let on = target.is("leather");
    let mut over = vec![(LEATHER, 3)];
    if !on {
        over.push((Picture { file: FRAME, from: [22, 0], size: [16, 16], whole: [38, 22] }, 3));
    }
    let picture = Picture { file: FRAME, from: [0, 0], size: [22, 22], whole: [38, 22] };
    Some(Shown { picture, over, letter: None, lines: if on { leather } else { camo }, all })
}

const TURNED: &str = "framedblocks:textures/overlay/camo_rotation_symbols.png";

fn camo(target: &Target<'_>) -> Option<Shown> {
    let turns = || {
        let placed = target.placed()?;
        let half = placed.second_hit(target.host, target.host.local_player()?, &target.hit);
        let camo = placed.frame.camos[usize::from(half)].as_ref()?;
        camo.fluid().is_some().then_some(camo.state).or_else(|| turned(target.host, camo.state))
    };
    Some(Shown::new(TURNED, [22, 22], turns().is_some(), [vec![say("camo_rotation.false")], vec![say("camo_rotation.true")]]))
}

fn trapdoor(target: &Target<'_>) -> Option<Shown> {
    let lines = ["false", "true"].map(|now| vec![say(&format!("trapdoor_texture_rotation.{now}")), say("trapdoor_texture_rotation.toggle")]);
    target.has("rotate_texture").then(|| Shown::new(TURNED, [22, 22], target.is("rotate_texture"), lines))
}

fn copycat(target: &Target<'_>) -> Option<Shown> {
    let lines = [
        vec![say("copycat_style.use_standard"), say("copycat_style.set_copycat")],
        vec![say("copycat_style.use_copycat"), say("copycat_style.set_standard")],
    ];
    let on = target.is("copycat_style");
    target.has("copycat_style").then(|| Shown::new("framedblocks:textures/overlay/copycat_style_symbols.png", [22, 22], on, lines))
}

pub fn layer() -> GuiLayer {
    GuiLayer { id: LAYER.into(), placement: GuiLayerPlacement::AboveAll }
}

pub fn draw(host: &dyn ClientHost, layer: &str, draw: &mut dyn DrawContext) {
    if layer == LAYER
        && let Some((shown, mode)) = find(host)
    {
        paint(host, &shown, mode, draw);
    }
}

/// The sign for what is in the hand and looked at, and how much of it the player wants to see.
fn find(host: &dyn ClientHost) -> Option<(Shown, i32)> {
    let most = settings::get(Set::MostSigns);
    let stack = host.local_held_stack(Hand::Main)?;
    let id = stack.item().id(host);
    let tool = id.strip_prefix("framedblocks:").filter(|tool| SIGNS.iter().any(|(_, with, _)| with == tool))?;
    if host.local_player()?.is_spectator(host) == Some(true) {
        return None;
    }
    let CrosshairTarget::Block { pos, state, hit, .. } = host.crosshair_target()? else { return None };
    let (block, own) = block_of(host, state)?;
    let target = Target { host, pos: [pos.x, pos.y, pos.z], hit, block, own };
    SIGNS.iter().filter(|(_, with, _)| *with == tool).find_map(|(set, _, show)| {
        let mode = settings::get(*set).min(most);
        if mode < ICON { None } else { Some((show(&target)?, mode)) }
    })
}

/// `BlockInteractOverlayWrapper.render`.
fn paint(host: &dyn ClientHost, shown: &Shown, mode: i32, draw: &mut dyn DrawContext) {
    let [width, height] = draw.size().map(|v| v as i32);
    let mut all = Vec::new();
    let [wide, high] = shown.picture.size;
    let (middle, center) = (width / 2, height / 2);
    symbol(host, shown, [middle + MARGIN, center - high / 2], &mut all);
    let player = host.local_player();
    let sneaks = || player.and_then(|player| player.entity().is_shift_key_down(host)) == Some(true);
    if mode < SNEAKING || mode < ALWAYS && !sneaks() {
        let _ = draw.gui_paint(&all);
        return;
    }
    let words = shown.all.iter().map(|line| host.text_width(line).unwrap_or(0)).max().unwrap_or(0);
    let text_high = LINE * shown.lines.len() as i32 - 3;
    let (box_wide, box_high) = (words + wide + AROUND, text_high.max(high));
    let x = middle - box_wide / 2;
    let y = (height - 80 - box_high).max(center + high / 2 + AROUND);
    // The bars above the hotbar: hearts and food, for who has them.
    let bars = if player.and_then(|player| player.is_creative(host)) == Some(true) { 39 } else { 49 };
    if y + box_high > height - bars - AROUND {
        let _ = draw.gui_paint(&all);
        return;
    }
    let _ = draw.gui_paint(&all);
    all.clear();
    tooltip_box(draw, [x - 2, y - 2, box_wide + 4, box_high + 4]);
    let top = y + ((high - text_high) / 2).max(0);
    all.extend(shown.lines.iter().enumerate().map(|(at, line)| words_at(line.clone(), x + wide + AROUND, top + LINE * at as i32)));
    symbol(host, shown, [x, y + box_high / 2 - high / 2], &mut all);
    let _ = draw.gui_paint(&all);
}

fn words_at(text: Text, x: i32, y: i32) -> GuiDraw {
    GuiDraw::Text { text, x, y, color: 0xFFFF_FFFF, shadow: true }
}

fn symbol(host: &dyn ClientHost, shown: &Shown, [x, y]: [i32; 2], all: &mut Vec<GuiDraw>) {
    let mut add = |picture: &Picture, x, y| {
        let Ok(id) = Identifier::parse(picture.file) else { return };
        let [w, h] = picture.size;
        all.push(GuiDraw::Texture { id, x, y, w, h, uv: picture.from.map(|v| v as f32), src: picture.size, tex: picture.whole, color: 0xFFFF_FFFF });
    };
    add(&shown.picture, x, y);
    for (picture, off) in &shown.over {
        add(picture, x + off, y + off);
    }
    if let Some(letter) = &shown.letter {
        let [wide, high] = shown.picture.size;
        let half = host.text_width(letter).unwrap_or(0) / 2;
        all.push(words_at(letter.clone(), x + wide / 2 - half, y + high * 3 / 4 - 4));
    }
}
