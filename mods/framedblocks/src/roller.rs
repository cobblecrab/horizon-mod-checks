//! The paint roller: `PaintRollerItem`, `PaintRollerContents`, `PaintRollerScreen` and `PaintRollerClientTooltipComponent` of the original.
use crate::entity::{Placed, is};
use crate::giving;
use crate::overlays::{self, Overlay};
use crate::tools::{colored, swings};

use std::sync::{Mutex, MutexGuard};

use mod_api::{
    LevelRef,
    BlockClick, ClientHost, Component, DrawContext, Flow, GuiDraw, Hand, Host, HostSide, Identifier, InteractionResult, ItemBarEvent, ItemPart, ItemStack,
    ItemStackedOnOtherEvent, LoopContext, LoopSide, OnItemUseFirstEvent, PlayerRef, Registrar, ScreenRenderPostEvent, ServerHost, SoundPlay,
    SoundSource, StackedOnOtherDirection, Tag, Text, TooltipComponentDrawEvent, TooltipComponentEvent, UseItemEvent,
};

pub const ROLLER: &str = "framedblocks:paint_roller";
const MOST: u32 = 256;

/// `framedblocks:paint_roller_contents`: the overlay in it, and for how many blocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paint {
    overlay: Option<String>,
    count: u32,
}

struct Contents;

impl Component for Contents {
    type Value = Paint;
    fn id(&self) -> &str {
        "framedblocks:paint_roller_contents"
    }
    fn decode(&self, value: &Tag) -> Option<Paint> {
        let count = match value.get("count")? {
            Tag::Byte(count) => u32::try_from(*count).ok()?,
            Tag::Short(count) => u32::try_from(*count).ok()?,
            Tag::Int(count) => u32::try_from(*count).ok()?,
            _ => return None,
        };
        match value.get("overlay") {
            Some(Tag::String(id)) if count <= MOST => Some(Paint { overlay: Some(id.to_string_lossy().to_string()), count }),
            None if count <= MOST => Some(Paint::default()),
            _ => None,
        }
    }
    fn encode(&self, value: Paint) -> Tag {
        let mut tag = mod_api::Compound::new();
        if let Some(id) = value.overlay {
            tag.insert("overlay".into(), Tag::String(id.as_str().into()));
        }
        tag.insert("count".into(), Tag::Int(value.count as i32));
        Tag::Compound(tag)
    }
}

fn paint(stack: &ItemStack) -> Paint {
    stack.get(&Contents).unwrap_or_default()
}

/// The overlay that is in it.
pub fn overlay(stack: &ItemStack) -> Option<String> {
    paint(stack).overlay
}

fn fill(stack: &mut ItemStack, paint: Paint) {
    if paint == Paint::default() {
        stack.remove(&Contents);
    } else {
        let _ = stack.set(&Contents, paint);
    }
}

/// What a click on a frame does: `Some(None)` takes the overlay off, `None` is refused.
fn paints(placed: &Placed, paint: &Paint) -> Option<Option<String>> {
    (placed.frame.overlay.is_some() == paint.overlay.is_none() && (paint.overlay.is_none() || paint.count > 0)).then(|| paint.overlay.clone())
}

fn clicked(host: &dyn Host, player: PlayerRef, pos: [i32; 3]) -> Option<Placed> {
    Placed::at(host, player.entity().level(host)?, pos)
}

/// The same for the player's own game. A click on anything that isn't a frame ends there too.
pub fn predict(host: &dyn Host, click: &BlockClick<'_>) -> Option<InteractionResult> {
    let stack = click.stack.filter(|stack| is(host, stack, ROLLER))?;
    let does = clicked(host, host.player(click.player)?, click.pos).and_then(|placed| paints(&placed, &paint(stack)));
    Some(if does.is_some() { InteractionResult::Success } else { InteractionResult::Fail })
}

#[derive(Clone, Copy)]
enum Heard {
    Filled,
    Full,
    Emptied,
}

/// The sounds of clicks in an inventory: a click itself can't play one.
static HEARD: Mutex<Vec<(LoopSide, u128, Heard)>> = Mutex::new(Vec::new());

fn heard() -> MutexGuard<'static, Vec<(LoopSide, u128, Heard)>> {
    HEARD.lock().unwrap_or_else(|e| e.into_inner())
}

fn hear(side: LoopSide) -> Vec<(u128, Heard)> {
    let mut heard = heard();
    if heard.is_empty() {
        return Vec::new();
    }
    let (now, later) = heard.drain(..).partition(|(of, ..)| *of == side);
    *heard = later;
    now.into_iter().map(|(_, player, sound)| (player, sound)).collect()
}

/// The sound, how loud and how high.
fn tone(sound: Heard, random: f32) -> (&'static str, f32, f32) {
    match sound {
        Heard::Filled => ("minecraft:item.bundle.insert", 0.8, 0.8 + random * 0.4),
        Heard::Emptied => ("minecraft:item.bundle.remove_one", 0.8, 0.8 + random * 0.4),
        Heard::Full => ("minecraft:item.bundle.insert_fail", 1.0, 1.0),
    }
}

/// Every tick of the server: who left it makes no sounds.
pub fn on_server(host: &dyn ServerHost) {
    let waits = |id: &u128| host.player(*id).is_none();
    let left: Vec<u128> = heard().iter().filter(|(side, ..)| *side == LoopSide::Server).map(|(_, id, _)| *id).collect();
    let left: Vec<u128> = left.into_iter().filter(waits).collect();
    if !left.is_empty() {
        heard().retain(|(_, id, _)| !left.contains(id));
    }
}

/// Every tick of a level, or of the region that has a part of it: everyone but the player who clicked hears it.
pub fn on_level(host: &mut dyn ServerHost, level: LevelRef) {
    if heard().is_empty() {
        return;
    }
    let who: Vec<u128> = heard().iter().filter(|(side, ..)| *side == LoopSide::Server).map(|(_, id, _)| *id).collect();
    let here: Vec<u128> = who.into_iter().filter(|id| host.player(*id).is_some_and(|player| crate::ticks_here(host, player, level))).collect();
    let now: Vec<_> = heard().extract_if(.., |(side, id, _)| *side == LoopSide::Server && here.contains(id)).collect();
    for (_, id, sound) in now {
        let Some(player) = host.player(id) else { continue };
        let Some(at) = player.entity().position(host) else { continue };
        let (sound, volume, pitch) = tone(sound, crate::acts::random(host, level));
        level.play_sound_except(host, sound, at, SoundSource::Players, volume, pitch, Some(player));
    }
}

/// `PaintRollerItem.overrideOtherStackedOnMe`: what is clicked on a roller in an inventory. `None`: the game goes on.
fn stacked(side: LoopSide, own: &mut Paint, other: Option<&mut Option<ItemStack>>, primary: bool, may: bool) -> Option<Heard> {
    let all = overlays::all(side);
    let of = |item| all.iter().filter(|overlay| overlay.item == item).max_by(|a, b| a.id.cmp(&b.id));
    let held = other?;
    match held.take() {
        Some(stack) if primary => {
            let Some(new) = of(stack.item()) else {
                *held = Some(stack);
                return None;
            };
            let mine = own.overlay.as_ref().and_then(|id| all.iter().find(|overlay| overlay.id == *id));
            let fits = own.overlay.is_none() || mine.is_some_and(|mine| mine.item == stack.item());
            if !(may && fits && own.count < MOST) {
                *held = Some(stack);
                return Some(Heard::Full);
            }
            let count = stack.count().min(MOST - own.count);
            *own = Paint { overlay: Some(own.overlay.take().unwrap_or_else(|| new.id.clone())), count: own.count + count };
            *held = stack.shrink(count);
            Some(Heard::Filled)
        }
        None if !primary => {
            let mine = own.overlay.as_ref().and_then(|id| all.iter().find(|overlay| overlay.id == *id));
            if let Some(mine) = mine.filter(|_| may && own.count > 0) {
                let count = own.count.min(mine.most);
                *held = ItemStack::new(mine.item, count);
                own.count -= count;
                if own.count == 0 {
                    own.overlay = None;
                }
            }
            Some(Heard::Emptied)
        }
        was => {
            *held = was;
            None
        }
    }
}

struct Roller;

pub fn register(registrar: &mut dyn Registrar) {
    let roller = registrar.item_key(ROLLER);
    registrar.item_part(roller, Roller);
}

/// `Mth.hsvToRgb` for a full, bright colour from red to green.
fn bar(part: f32) -> (i32, u32) {
    let hue = part / 3.0 * 6.0;
    let rest = hue - hue.floor();
    let (red, green) = if hue < 1.0 { (1.0, rest) } else if hue < 2.0 { (1.0 - rest, 1.0) } else { (0.0, 1.0) };
    let byte = |v: f32| ((v * 255.0) as i32).clamp(0, 255) as u32;
    (((13.0 * part).floor() as i32).clamp(0, 13), byte(red) << 16 | byte(green) << 8)
}

const LINE: i32 = 9;
const BAR: [i32; 2] = [96, 9];

fn lines(stack: &ItemStack) -> [Text; 2] {
    let paint = paint(stack);
    let kind = match &paint.overlay {
        Some(id) => colored(overlays::name(id), "white"),
        None => {
            let mut style = mod_api::text::TextStyle::default();
            (style.color, style.italic) = (Some("white".into()), Some(true));
            Text::translate("value.framedblocks.paint_roller.stored.type.none", vec![]).with_style(style)
        }
    };
    let count = colored(Text::literal(paint.count.to_string()), "white");
    let line = |name: &str, value| colored(Text::translate(format!("label.framedblocks.paint_roller.stored.{name}"), vec![value]), "gold");
    [line("type", kind), line("count", count)]
}

#[mod_api::horizon_part]
impl ItemPart for Roller {
    /// Opens the list of everything a roller can put on a frame. The original has a window without slots for it, which the server opens.
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if event.hand != Hand::Main {
            return None;
        }
        Some(match host {
            HostSide::Client(host) => {
                open(host, event.stack);
                InteractionResult::Success
            }
            HostSide::Server(host) => swings(host, event.player),
        })
    }

    fn on_item_use_first(&self, host: &mut dyn ServerHost, event: &mut OnItemUseFirstEvent<'_>) -> Option<InteractionResult> {
        let player = host.player(event.click.player)?;
        let mut paint = paint(event.stack);
        let Some(mut placed) = clicked(host, player, event.click.pos) else { return Some(InteractionResult::Fail) };
        let Some(overlay) = paints(&placed, &paint) else { return Some(InteractionResult::Fail) };
        if overlay.is_none() {
            let old = placed.frame.overlay.as_ref().and_then(|id| overlays::with(LoopSide::Server, id, |overlay| overlay.item));
            if let Some(old) = old {
                giving::item(host, player, old);
            }
        } else if !player.has_infinite_materials(host).unwrap_or(false) {
            // The overlay stays when nothing is left.
            paint.count -= 1;
            let mut stack = event.stack.clone();
            fill(&mut stack, paint);
            if let Some(living) = host.living(player.entity())
                && let Err(error) = living.set_hand_item(host, event.click.hand, Some(stack))
            {
                say!("[{}] couldn't take paint: {error:?}", crate::ID);
            }
        }
        placed.change(host, |frame| frame.overlay = overlay);
        Some(InteractionResult::Success)
    }

    fn item_stacked_on_other(&self, context: &dyn LoopContext, event: &mut ItemStackedOnOtherEvent<'_, '_>) -> Flow {
        let click = &mut *event.event;
        if click.direction() != StackedOnOtherDirection::OtherStackedOnMe {
            return Flow::Continue;
        }
        let Some(mut roller) = click.clicked.item() else { return Flow::Continue };
        let (mut own, mut held) = (paint(&roller), click.carried.get().cloned());
        let before = (own.clone(), held.clone());
        let may = click.clicked.allow_modification();
        let Some(sound) = stacked(context.side(), &mut own, Some(&mut held), click.primary, may) else { return Flow::Continue };
        if before.0 != own {
            fill(&mut roller, own);
            click.clicked.set(Some(roller));
            click.carried.set(held);
        }
        if let Some(player) = click.player {
            heard().push((context.side(), player, sound));
        }
        click.cancellation_result = true;
        Flow::Cancel
    }

    fn item_bar(&self, _: &dyn ClientHost, event: &mut ItemBarEvent<'_>) {
        let paint = paint(event.stack);
        if paint.overlay.is_some() {
            *event.bar = Some(bar(paint.count as f32 / MOST as f32));
        }
    }

    fn tooltip_component(&self, host: &dyn ClientHost, event: &mut TooltipComponentEvent<'_>) -> Option<[f32; 2]> {
        let wide = lines(event.stack).iter().map(|line| host.text_width(line).unwrap_or(0)).fold(BAR[0], i32::max);
        Some([wide as f32, ((LINE + 1) * 2 + BAR[1] + 2) as f32])
    }

    fn tooltip_component_draw(&self, _: &dyn ClientHost, event: &mut TooltipComponentDrawEvent<'_>) {
        let [x, y] = event.origin.map(|v| v as i32);
        let [kind, count] = lines(event.stack);
        let paint = paint(event.stack);
        let part = if paint.overlay.is_some() { paint.count as f32 / MOST as f32 } else { 0.0 };
        let top = y + (LINE + 1) * 2;
        let end = x + 1 + (part * (BAR[0] - 2) as f32) as i32;
        let text = |text, y| GuiDraw::Text { text, x, y, color: 0xFFFF_FFFF, shadow: true };
        let fill = |x0, y0, x1, y1, color| GuiDraw::Fill { x0, y0, x1, y1, color };
        let _ = event.draw.gui_paint(&[
            text(kind, y),
            text(count, y + LINE + 1),
            fill(x, top, x + BAR[0], top + BAR[1], 0xFF40_4040),
            fill(x + 1, top + 1, end, top + BAR[1] - 1, 0xFF00_FF00),
            fill(end, top + 1, x + BAR[0] - 1, top + BAR[1] - 1, 0xFF00_0000),
        ]);
    }
}

// The screen

pub const SCREEN: &str = crate::ID;
pub const SIZE: [i32; 2] = [144, 176];
/// The list in it: where it starts, and how big it is.
const LIST: [i32; 4] = [8, 18, 128, 150];
const ROW: i32 = 24;
const SCROLLER: [i32; 2] = [6, 27];
const DARK: u32 = 0xFF40_4040;

struct Open {
    /// The roller it was opened with, and the place it is in.
    stack: ItemStack,
    slot: Option<usize>,
    scrolled: i32,
    drags: bool,
    /// Closed by a key; done with the next tick.
    closes: bool,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open(host: &mut dyn ClientHost, stack: &ItemStack) {
    let slot = host.local_player().and_then(|player| player.selected_slot(host));
    *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Open { stack: stack.clone(), slot, scrolled: 0, drags: false, closes: false });
    host.mod_screen_open(SCREEN);
}

/// Every tick of the player's own game.
pub fn on_client(host: &mut dyn ClientHost) {
    for (id, sound) in hear(LoopSide::Client) {
        let Some(at) = host.player(id).and_then(|player| player.entity().position(host)) else { continue };
        let (sound, volume, pitch) = tone(sound, (host.millis() % 1000) as f32 / 1000.0);
        let _ = host.play_local_sound(&SoundPlay::at(sound, SoundSource::Players, at).with_volume(volume).with_pitch(pitch), 0);
    }
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(now) = open.as_ref() else { return };
    let still = !now.closes
        && host.local_held_stack(Hand::Main).as_ref() == Some(&now.stack)
        && host.local_player().and_then(|player| player.selected_slot(host)) == now.slot;
    if host.mod_screen() != Some(SCREEN) {
        *open = None;
    } else if !still {
        *open = None;
        host.mod_screen_close(SCREEN);
    }
}

fn with<R>(host: &dyn ClientHost, act: impl FnOnce(&mut Open) -> R) -> Option<R> {
    if host.mod_screen() != Some(SCREEN) {
        return None;
    }
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(act)
}

pub fn corner(size: [f32; 2]) -> [i32; 2] {
    [0, 1].map(|axis| (size[axis] as i32 - SIZE[axis]) / 2)
}

/// `Rect.contains` of the original, where the edges at the far sides count too.
fn within([x, y, w, h]: [i32; 4], [at_x, at_y]: [f32; 2]) -> bool {
    let (at_x, at_y) = (at_x.floor() as i32, at_y.floor() as i32);
    (x..=x + w).contains(&at_x) && (y..=y + h).contains(&at_y)
}

/// The list on the screen, and how far it can be scrolled.
fn list([left, top]: [i32; 2]) -> ([i32; 4], i32) {
    let [x, y, w, h] = LIST;
    ([left + x, top + y, w, h], overlays::all(LoopSide::Client).len() as i32 * ROW - h)
}

/// Where the screen begins, for the mouse: the whole window belongs to it.
fn start(rect: [f32; 4]) -> [i32; 2] {
    corner([rect[2], rect[3]])
}

pub fn press(host: &dyn ClientHost, rect: [f32; 4], mouse: [f32; 2], button: i32) -> Flow {
    let done = with(host, |open| {
        let ([x, y, w, h], most) = list(start(rect));
        open.drags = button == 0 && most > 0 && within([x + w - SCROLLER[0], y, SCROLLER[0], h], mouse);
    });
    if done.is_some() { Flow::Cancel } else { Flow::Continue }
}

pub fn release(host: &dyn ClientHost) -> Flow {
    if with(host, |open| open.drags = false).is_some() { Flow::Cancel } else { Flow::Continue }
}

pub fn drag(host: &dyn ClientHost, rect: [f32; 4], mouse: [f32; 2]) -> Flow {
    let done = with(host, |open| {
        if open.drags {
            let ([_, y, _, h], most) = list(start(rect));
            let way = f64::from(h - SCROLLER[1]);
            let at = (f64::from(mouse[1]) - f64::from(y) - f64::from(SCROLLER[1]) / 2.0).clamp(0.0, way);
            open.scrolled = (f64::from(most) * (at / way)).round() as i32;
        }
    });
    if done.is_some() { Flow::Cancel } else { Flow::Continue }
}

pub fn wheel(host: &dyn ClientHost, rect: [f32; 4], mouse: [f32; 2], by: f64) -> Flow {
    let done = with(host, |open| {
        let (area, most) = list(start(rect));
        if within(area, mouse) && most > 0 {
            open.scrolled = (open.scrolled - (by * 10.0) as i32).clamp(0, most);
        }
    });
    if done.is_some() { Flow::Cancel } else { Flow::Continue }
}

/// The key that opens the inventory closes this too. Escape is left to the game.
pub fn key(host: &dyn ClientHost, key: &str) -> Flow {
    if key == "key.keyboard.escape" {
        return Flow::Continue;
    }
    let label = |glyph: Option<mod_api::InputGlyph>| glyph.map(|glyph| glyph.label().to_owned());
    let closes = label(host.key_input_glyph(key)).is_some_and(|key| label(host.input_glyph("key.inventory")) == Some(key));
    if with(host, |open| open.closes |= closes).is_some() { Flow::Cancel } else { Flow::Continue }
}

/// Before all others that draw on a screen, so that what another mod puts beside it isn't below its shade.
pub fn draw(host: &dyn ClientHost, draw: &mut dyn DrawContext) {
    let Some(scrolled) = with(host, |open| open.scrolled) else { return };
    let size = draw.size();
    let at = corner(size);
    draw.fill_gradient([0.0, 0.0, size[0], size[1]], 0xC010_1010, 0xD010_1010);
    let label = |text: &str, y| GuiDraw::Text { text: Text::translate(text, vec![]), x: at[0] + 8, y: at[1] + y, color: DARK, shadow: false };
    let mut first = vec![
        GuiDraw::Texture {
            id: Identifier::parse("framedblocks:textures/gui/paint_roller.png").expect("a name"),
            x: at[0],
            y: at[1],
            w: SIZE[0],
            h: SIZE[1],
            uv: [0.0; 2],
            src: SIZE,
            tex: [256; 2],
            color: 0xFFFF_FFFF,
        },
        label("title.framedblocks.paint_roller", 6),
    ];
    let overlays = overlays::all(LoopSide::Client);
    // The original writes it on every window; the list lies over it.
    if overlays.len() < 3 {
        first.push(label("container.inventory", SIZE[1] - 94));
    }
    let _ = draw.gui_paint(&first);

    let ([x, y, wide, high], most) = list(at);
    let wide = if most > 0 { wide - SCROLLER[0] } else { wide };
    let area = [x, y, wide, high];
    let _ = draw.push_clip(area.map(|v| v as f32));
    for (row, overlay) in overlays.iter().enumerate() {
        let top = y - scrolled + row as i32 * ROW;
        if top + ROW > y && top <= y + high {
            entry(host, draw, overlay, [x, top, wide]);
        }
    }
    let _ = draw.pop_clip();
    if most > 0 {
        let by = ((high - SCROLLER[1]) as f32 * (scrolled as f32 / most as f32)) as i32;
        let _ = draw.gui_paint(&[sprite("minecraft:container/villager/scroller", [x + wide, y + by, SCROLLER[0], SCROLLER[1]], 0xFFFF_FFFF)]);
    }
}

/// What the row below the mouse is, over everything.
pub fn after(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    let Some(scrolled) = with(host, |open| open.scrolled) else { return };
    let (draw, mouse) = (&mut *event.draw, event.screen.mouse);
    let (area, most) = list(corner(draw.size()));
    let [x, y, wide, high] = area;
    let area = [x, y, if most > 0 { wide - SCROLLER[0] } else { wide }, high];
    if !within(area, mouse) {
        return;
    }
    let row = (mouse[1].floor() as i32 - y + scrolled) / ROW;
    let overlays = overlays::all(LoopSide::Client);
    let Some(overlay) = usize::try_from(row).ok().and_then(|row| overlays.get(row)) else { return };
    let item = host.hover_name_text(&ItemStack::of(overlay.item)).unwrap_or_else(|_| Text::literal(""));
    let source = Text::translate("label.framedblocks.paint_roller.source_item", vec![colored(item, "white")]);
    crate::saw_screen::tip(host, draw, &[overlay.name(), colored(source, "gold")], mouse);
}

pub fn sprite(name: &'static str, [x, y, w, h]: [i32; 4], color: u32) -> GuiDraw {
    GuiDraw::Sprite { sprite: name.into(), x, y, w, h, region: None, color, blend: mod_api::client::hud_layout::Blend::Textured }
}

fn entry(host: &dyn ClientHost, draw: &mut dyn DrawContext, overlay: &Overlay, [x, y, wide]: [i32; 3]) {
    // Its edge keeps its width, as `blitSprite` does it with a picture that says so.
    draw.gui_nine_slice("gui/sprites/toast/tutorial", [x, y, wide, ROW].map(|v| v as f32), 0xFFFF_FFFF);
    let _ = draw.gui_paint(&[
        GuiDraw::Texture {
            id: overlay.texture.clone(),
            x: x + 4,
            y: y + 4,
            w: 16,
            h: 16,
            uv: [0.0; 2],
            src: [16; 2],
            tex: [16; 2],
            color: overlay.color(host),
        },
    ]);
    scrolling(host, draw, overlay.name(), [x + 24, x + wide - 4], y + 4, DARK);
    draw.item(overlay.item, [(x + 24) as f32, (y + 12) as f32], 8.0);
}

/// `GuiGraphicsExtractor.drawScrollingString`: a text that doesn't fit moves to and fro.
fn scrolling(host: &dyn ClientHost, draw: &mut dyn DrawContext, text: Text, [from, to]: [i32; 2], y: i32, color: u32) {
    let wide = host.text_width(&text).unwrap_or(0);
    let room = to - from;
    let line = |x| [GuiDraw::Text { text: text.clone(), x, y, color, shadow: false }];
    if wide <= room {
        let _ = draw.gui_paint(&line(from));
        return;
    }
    let by = shift(wide - room, host.millis() as f64 / 1000.0);
    let _ = draw.push_clip([from as f32, (y - 1) as f32, room as f32, 10.0]);
    let _ = draw.gui_paint(&line(from - by));
    let _ = draw.pop_clip();
}

/// How far a text that is `over` too long has moved after so many seconds.
fn shift(over: i32, seconds: f64) -> i32 {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let period = (f64::from(over) * 0.5).max(3.0);
    let part = (FRAC_PI_2 * (TAU * seconds / period).cos()).sin() / 2.0 + 0.5;
    (part * f64::from(over)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_goes_from_red_to_green() {
        assert_eq!(bar(0.0), (0, 0xFF_0000));
        assert_eq!(bar(1.0), (13, 0x00_FF00));
        assert_eq!(bar(0.5), (6, 0xFF_FF00));
        assert_eq!(bar(1.0 / 256.0).0, 0);
    }

    #[test]
    fn paint_is_saved_as_the_original_does() {
        for paint in [Paint::default(), Paint { overlay: Some("framedblocks:moss".into()), count: 0 }, Paint { overlay: Some("a:b".into()), count: 256 }] {
            assert_eq!(Contents.decode(&Contents.encode(paint.clone())), Some(paint));
        }
        let more = Paint { overlay: Some("a:b".into()), count: 257 };
        assert_eq!(Contents.decode(&Contents.encode(more)), None);
    }

    #[test]
    fn a_long_text_moves_to_and_fro() {
        assert_eq!(shift(10, 0.0), 10);
        assert_eq!(shift(10, 2.5), 0);
        assert_eq!(shift(4, 1.5), 0);
    }
}
