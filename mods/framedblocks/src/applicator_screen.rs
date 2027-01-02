//! The window of the camo applicator: `CamoApplicatorScreen` of the original.
use crate::applicator::{self, CAMOS, CHANGES, Change, Config, Content, MENU, MODES, MOST};
use crate::roller::sprite;
use crate::tools::colored;

use std::sync::Mutex;

use mod_api::client::hud_layout::Blend;
use mod_api::text::TextStyle;
use mod_api::{
    ClientHost, CursorShape, DrawContext, Flow, GuiDraw, Hand, Identifier, ItemStack, ItemTooltipEvent, MenuScreenDrawEvent, Screen,
    ScreenRenderPostEvent, ScreenView, SoundPlay, Text,
};

const SIZE: [i32; 2] = [176, 195];
const SLOT: i32 = 18;
/// Where the blocks begin, and the slot for what goes on a frame.
const FIRST: [i32; 2] = [8, 17];
const INPUT: [i32; 2] = [152, 17];
const DARK: u32 = 0xFF40_4040;
/// The four bars that show how much there is of each of them.
const BAR: [i32; 4] = [100, 26, 6, 64];
const BARS_APART: i32 = 13;
/// The settings at the side: closed, open, and the button that opens them.
const CLOSED: [i32; 4] = [172, 0, 28, 28];
const OPENED: [i32; 4] = [172, 0, 105, 145];
const BUTTON: [i32; 4] = [174, 2, 24, 24];
const MODE: [i32; 4] = [178, 41, 90, 20];
const BOX: [i32; 4] = [178, 77, 13, 13];
const BOXES_APART: i32 = 16;

const KINDS: [(&str, &str, &str); 4] = [
    ("glowing", "framedblocks:camo_applicator/modifier_glowing", "minecraft:glowstone_dust"),
    ("intangible", "framedblocks:camo_applicator/modifier_intangible", "framedblocks:phantom_paste"),
    ("reinforced", "framedblocks:camo_applicator/modifier_reinforced", "framedblocks:framed_reinforcement"),
    ("emissive", "framedblocks:camo_applicator/modifier_emissive", "framedblocks:glow_paste"),
];

struct Shown {
    /// Which window this is about.
    id: usize,
    open: bool,
    /// What the buttons say: they change at once, before the server answers.
    mode: usize,
    applies: [bool; 4],
    /// The button for the mode keeps its white edge until another one is clicked.
    chosen: bool,
    /// Where the window begins, and where the mouse is in it.
    mouse: [f32; 2],
    asked: Vec<Change>,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

fn place(slot: usize) -> [i32; 2] {
    if slot < CAMOS { [FIRST[0] + slot as i32 % 4 * SLOT, FIRST[1] + slot as i32 / 4 * SLOT] } else { INPUT }
}

pub fn layout() -> Screen {
    Screen {
        width: SIZE[0] as f32,
        height: SIZE[1] as f32,
        slots: (0..=CAMOS).map(|slot| Some(place(slot).map(|v| v as f32))).collect(),
        inventory_y: 113.0,
        inventory_x: 8.0,
        own_labels: true,
        own_background: true,
        recipe_book: None,
        recipe_book_toggle: None,
    }
}

fn held(host: &dyn ClientHost) -> Option<(Config, Content)> {
    let hand = |hand| host.local_held_stack(hand).filter(|stack| crate::entity::is(host, stack, applicator::APPLICATOR));
    let stack = hand(Hand::Main).or_else(|| hand(Hand::Off))?;
    Some((applicator::config(&stack), applicator::content(host, &stack)))
}

fn within([x, y, w, h]: [i32; 4], [at_x, at_y]: [f32; 2]) -> bool {
    (x as f32..(x + w) as f32).contains(&at_x) && (y as f32..(y + h) as f32).contains(&at_y)
}

fn box_of(kind: usize) -> [i32; 4] {
    [BOX[0], BOX[1] + BOXES_APART * kind as i32, BOX[2], BOX[3]]
}

fn over_slot(mouse: [f32; 2]) -> Option<usize> {
    // `isHovering`: a pixel more on every side.
    (0..=CAMOS).find(|slot| within([place(*slot)[0] - 1, place(*slot)[1] - 1, SLOT, SLOT], mouse))
}

/// The bar the mouse is over.
fn over_bar([x, y]: [f32; 2]) -> Option<usize> {
    let (x, y) = (x.floor() as i32 - BAR[0], y.floor() as i32 - BAR[1]);
    let bar = usize::try_from(x.div_euclid(BARS_APART)).ok()?;
    ((0..BAR[3]).contains(&y) && bar < KINDS.len() && x.rem_euclid(BARS_APART) < BAR[2]).then_some(bar)
}

fn with<R>(act: impl FnOnce(&mut Shown) -> R) -> Option<R> {
    SHOWN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(act)
}

fn is_mine(screen: &ScreenView<'_>) -> bool {
    screen.menu == Some(MENU)
}

fn mouse(screen: &ScreenView<'_>) -> [f32; 2] {
    [screen.mouse[0] - screen.rect[0], screen.mouse[1] - screen.rect[1]]
}

/// Before every frame, and every tick: sends what was clicked, and forgets a window that closed.
pub fn frame(host: &mut dyn ClientHost) {
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(now) = shown.as_mut() else { return };
    let asked = std::mem::take(&mut now.asked);
    if host.current_screen().is_none() {
        *shown = None;
    }
    drop(shown);
    for change in asked {
        if let Some(Err(error)) = CHANGES.get().map(|to| to.send(host, &change)) {
            say!("[{}] the server didn't get a setting: {error:?}", crate::ID);
        }
    }
}

fn click(host: &dyn ClientHost) {
    let _ = host.play_local_sound(&SoundPlay::ui("minecraft:ui.button.click").with_volume(0.25), 0);
}

fn turn(shown: &mut Shown, by: usize) {
    shown.mode = (shown.mode + by) % MODES.len();
    shown.asked.push(Change::Mode(shown.mode as i32));
}

pub fn press(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32, modifiers: u32) -> Flow {
    if !is_mine(screen) {
        return Flow::Continue;
    }
    let mouse = mouse(screen);
    let done = with(|shown| {
        if within(BUTTON, mouse) {
            shown.open = !shown.open;
        } else if !shown.open || button != 0 {
            return false;
        } else if within(MODE, mouse) {
            // With shift it goes back.
            shown.chosen = true;
            turn(shown, if modifiers & 1 == 0 { 1 } else { MODES.len() - 1 });
        } else if let Some(kind) = (0..KINDS.len()).find(|kind| within(box_of(*kind), mouse)) {
            shown.chosen = false;
            shown.applies[kind] = !shown.applies[kind];
            shown.asked.push(Change::Apply { kind: kind as i32, on: shown.applies[kind] });
        } else {
            return false;
        }
        true
    });
    if done == Some(true) {
        click(host);
        return Flow::Cancel;
    }
    Flow::Continue
}

/// How much room the settings at the side take.
#[cfg(feature = "jei")]
pub fn side() -> [i32; 4] {
    if with(|shown| shown.open) == Some(true) { OPENED } else { CLOSED }
}

/// S chooses the block under the mouse. The wheel does nothing here: a window with slots never hands it on to its buttons.
pub fn key(screen: &ScreenView<'_>, key: &str) -> Flow {
    if !is_mine(screen) || key != "key.keyboard.s" {
        return Flow::Continue;
    }
    let Some(slot) = over_slot(mouse(screen)).filter(|slot| *slot < CAMOS) else { return Flow::Continue };
    with(|shown| shown.asked.push(Change::Slot(slot as i32)));
    Flow::Cancel
}

/// Everything under the items.
pub fn draw(host: &dyn ClientHost, event: &mut MenuScreenDrawEvent<'_>) {
    let Some((config, content)) = held(host) else { return };
    let [left, top] = event.origin.map(|v| v.round() as i32);
    let mut known = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let shown = known.get_or_insert_with(|| Shown { id: 0, open: false, mode: config.mode, applies: config.applies, chosen: false, mouse: [-1.0; 2], asked: Vec::new() });
    shown.id += 1;
    let (open, mode, applies, lit) = (shown.open, shown.mode, shown.applies, shown.chosen || within(MODE, shown.mouse));
    drop(known);

    let at = |[x, y, w, h]: [i32; 4]| [left + x, top + y, w, h];
    let text = |key: &str, x: i32, y: i32| GuiDraw::Text { text: Text::translate(key, vec![]), x: left + x, y: top + y, color: DARK, shadow: false };
    let white = 0xFFFF_FFFF;
    let mut draws = vec![GuiDraw::Texture {
        id: Identifier::parse("framedblocks:textures/gui/camo_applicator.png").expect("a name"),
        x: left,
        y: top,
        w: SIZE[0],
        h: SIZE[1],
        uv: [0.0; 2],
        src: SIZE,
        tex: [256; 2],
        color: white,
    }];
    for (kind, (_, bar, _)) in KINDS.iter().enumerate() {
        let high = (content.stores[kind] as f32 / MOST as f32 * BAR[3] as f32).ceil() as i32;
        if high > 0 {
            draws.push(GuiDraw::Sprite {
                sprite: (*bar).into(),
                x: left + BAR[0] + BARS_APART * kind as i32,
                y: top + BAR[1] + BAR[3] - high,
                w: BAR[2],
                h: high,
                region: Some([BAR[2], BAR[3], 0, BAR[3] - high]),
                color: white,
                blend: Blend::Textured,
            });
        }
    }
    let _ = event.draw.gui_paint(&draws);
    for (kind, (.., item)) in KINDS.iter().enumerate() {
        if let Some(item) = Identifier::parse(item).ok().and_then(|id| host.item_key(&id)) {
            let x = left + BAR[0] + BARS_APART * kind as i32 - 1;
            event.draw.item(item, [x as f32, (top + BAR[1] + BAR[3] + 1) as f32], 8.0);
        }
    }

    let [x, y] = place(config.slot);
    let mut draws = tab(at(if open { OPENED } else { CLOSED }));
    draws.extend([
        sprite("framedblocks:camo_applicator/config_button", at(BUTTON), white),
        text("title.framedblocks.camo_applicator", 8, 6),
        text("container.inventory", 8, SIZE[1] - 94),
        sprite("framedblocks:camo_applicator/selection", at([x - 2, y - 2, 20, 20]), 0xFFFF_6666),
    ]);
    if open {
        draws.push(text("label.framedblocks.camo_applicator.config", 200, 10));
        draws.push(text("label.framedblocks.camo_applicator.config.mode", MODE[0], 32));
        draws.push(text("label.framedblocks.camo_applicator.config.modifiers", MODE[0], 68));
        for (kind, (name, ..)) in KINDS.iter().enumerate() {
            let place = box_of(kind);
            draws.push(sprite(if applies[kind] { "framedblocks:indicator_checked" } else { "framedblocks:indicator" }, at(place), white));
            draws.push(text(&format!("tooltip.framedblocks.camo_applicator.modifier.type.{name}"), place[0] + BOX[2] + 3, place[1] + 3));
        }
    }
    let _ = event.draw.gui_paint(&draws);
    if open {
        let label = colored(mode_text(mode, ""), "white");
        let _ = event.draw.widget_button(at(MODE).map(|v| v as f32), &label, true, lit);
    }
}

/// The picture behind the settings: its edges stay as thick as they are, and what is between them repeats.
fn tab([left, top, wide, high]: [i32; 4]) -> Vec<GuiDraw> {
    /// How big the picture is, and its edges: before and after.
    const WHOLE: i32 = 64;
    const EDGE: [i32; 2] = [3, 4];
    // Along one side: where a piece goes, how long it is, and where it begins in the picture.
    let pieces = |long: i32| {
        let (inner, end) = (WHOLE - EDGE[0] - EDGE[1], long - EDGE[1]);
        let middle = (EDGE[0]..end).step_by(inner as usize).map(move |at| (at, inner.min(end - at), EDGE[0]));
        [(0, EDGE[0], 0)].into_iter().chain(middle).chain([(end, EDGE[1], WHOLE - EDGE[1])])
    };
    let piece = |(y, h, v): (i32, i32, i32)| {
        pieces(wide).map(move |(x, w, u)| GuiDraw::Sprite {
            sprite: "framedblocks:camo_applicator/config_tab".into(),
            x: left + x,
            y: top + y,
            w,
            h,
            region: Some([WHOLE, WHOLE, u, v]),
            color: 0xFFFF_FFFF,
            blend: Blend::Textured,
        })
    };
    pieces(high).flat_map(piece).collect()
}

fn mode_text(mode: usize, more: &str) -> Text {
    Text::translate(format!("desc.framedblocks.camo_applicator.mode.{}{more}", MODES[mode]), vec![])
}

/// "Press [S] to select this slot."
fn hint(host: &dyn ClientHost) -> Text {
    let key = host.key_input_glyph("key.keyboard.s").map_or_else(|| "S".to_owned(), |glyph| glyph.label().to_owned());
    let mut style = TextStyle::default();
    (style.color, style.italic) = (Some("gray".into()), Some(true));
    let key = colored(Text::literal(key), "gold");
    Text::translate("tooltip.framedblocks.camo_applicator.select", vec![key]).with_style(style)
}

/// Everything over the items: where the mouse is, and what it says there.
pub fn after(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if !is_mine(event.screen) {
        return;
    }
    let mouse = mouse(event.screen);
    let Some((open, mode)) = with(|shown| {
        shown.mouse = mouse;
        (shown.open, shown.mode)
    }) else {
        return;
    };
    let Some((config, content)) = held(host) else { return };
    let say = |lines: &[Text], draw: &mut dyn DrawContext| crate::saw_screen::tip(host, draw, lines, event.screen.mouse);
    let on_box = (0..KINDS.len()).any(|kind| within(box_of(kind), mouse));
    if within(MODE, mouse) && open {
        event.draw.request_cursor(CursorShape::PointingHand);
        // `Tooltip.splitTooltip`
        let lines = host.text_split(&mode_text(mode, ".tooltip"), 170).unwrap_or_default();
        crate::saw_screen::by_widget(host, &mut *event.draw, &lines, crate::saw_screen::place(event.screen, MODE), event.screen.mouse);
    } else if on_box && open {
        event.draw.request_cursor(CursorShape::PointingHand);
    } else if let Some(bar) = over_bar(mouse) {
        let count = |count: i32| Text::literal(count.to_string());
        let lines = [
            Text::translate(format!("tooltip.framedblocks.camo_applicator.modifier.type.{}", KINDS[bar].0), vec![]),
            Text::translate("tooltip.framedblocks.camo_applicator.modifier.amount", vec![count(content.stores[bar]), count(MOST)]),
            Text::translate("tooltip.framedblocks.camo_applicator.modifier.active", vec![applicator::truth(config.applies[bar])]),
        ];
        say(&lines, &mut *event.draw);
    } else if over_slot(mouse).is_some_and(|slot| slot < CAMOS && slot != config.slot)
        && host.screen_hovered_stack().is_none()
        && !carries(host)
    {
        say(&[hint(host)], &mut *event.draw);
    }
}

fn carries(host: &dyn ClientHost) -> bool {
    let menu = host.local_player().and_then(|player| player.container_menu(host));
    menu.and_then(|menu| menu.carried(host)).flatten().is_some()
}

/// The same line under what an item in one of the slots says of itself.
pub fn tooltip(host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
    let Some(mouse) = with(|shown| shown.mouse) else { return };
    let Some(slot) = over_slot(mouse).filter(|slot| *slot < CAMOS) else { return };
    let Some((config, content)) = held(host) else { return };
    let same = |stack: &ItemStack| stack.item() == event.stack.item();
    if slot != config.slot && content.camos[slot].as_ref().is_some_and(same) {
        event.lines.push((Text::literal(""), 0xFFFF_FFFF));
        event.lines.push((hint(host), 0xFFFF_FFFF));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_is_covered_once() {
        for [w, h] in [[CLOSED[2], CLOSED[3]], [OPENED[2], OPENED[3]]] {
            let mut seen = vec![0; (w * h) as usize];
            for draw in tab([0, 0, w, h]) {
                let GuiDraw::Sprite { x, y, w: wide, h: high, region: Some([_, _, u, v]), .. } = draw else { panic!("only sprites") };
                assert!(u + wide <= 64 && v + high <= 64);
                (y..y + high).for_each(|y| (x..x + wide).for_each(|x| seen[(y * w + x) as usize] += 1));
            }
            assert!(seen.iter().all(|times| *times == 1));
        }
    }

    #[test]
    fn what_is_under_the_mouse() {
        assert_eq!(over_slot([7.0, 16.0]), Some(0));
        assert_eq!(over_slot([6.9, 16.0]), None);
        assert_eq!(over_slot([8.0 + 18.0 * 3.0, 17.0 + 18.0 * 3.0]), Some(15));
        assert_eq!(over_slot([152.0, 17.0]), Some(16));
        assert_eq!([over_bar([100.0, 26.0]), over_bar([105.9, 89.9]), over_bar([106.0, 30.0]), over_bar([99.0, 30.0])], [Some(0), Some(0), None, None]);
        assert_eq!([over_bar([139.0, 26.0]), over_bar([152.0, 26.0]), over_bar([139.0, 90.0])], [Some(3), None, None]);
    }
}
