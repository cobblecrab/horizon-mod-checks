//! Where a player writes on a sign: the original's `FramedSignScreen`, which is the game's own window (`AbstractSignEditScreen`) with a
//! picture of the framed sign in it.
use crate::draw::{item, store};
use crate::entity::block_of;
use crate::saw_screen;
use crate::sign::{self, Form, Side};
use crate::states;

use std::sync::Mutex;

use mod_api::client::widgets::{EditKey, TextEdit};
use mod_api::{ClientHost, Compound, CursorShape, DrawContext, Flow, ScreenRenderPostEvent, ScreenView, SoundPlay, Tag, Text};

/// `SignEditScreen.MAGIC_SCALE_NUMBER`, and how big the letters are.
const BIG: f32 = 62.500_004;
const LETTERS: f32 = 0.976_562_8;
const DONE: [i32; 2] = [200, 20];

struct Open {
    pos: [i32; 3],
    front: bool,
    /// The side as it was, for its colour.
    side: Side,
    form: Form,
    lines: [String; 4],
    line: usize,
    edit: TextEdit,
    since: i64,
    closes: bool,
}

/// What the server asked for. The sign may get here a little later than that.
struct Asked {
    pos: [i32; 3],
    front: bool,
    since: Option<i64>,
}

static ASKED: Mutex<Option<Asked>> = Mutex::new(None);
static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn opened() -> std::sync::MutexGuard<'static, Option<Open>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn ask(pos: [i32; 3], front: bool) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Asked { pos, front, since: None });
}

fn there(host: &dyn ClientHost, pos: [i32; 3]) -> Option<Form> {
    sign::form(host, host.client_session().client_level()?.block_state(host, pos)?)
}

fn kept(host: &dyn ClientHost, pos: [i32; 3]) -> Option<Compound> {
    host.block_entity(host.client_session().client_level()?, pos)?.data(host)
}

fn begin(host: &mut dyn ClientHost) {
    /// How long a sign that isn't there yet is waited for, in thousandths of a second.
    const PATIENCE: i64 = 1000;
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    let Some(wish) = asked.as_mut() else { return };
    let now = host.millis() as i64;
    let since = *wish.since.get_or_insert(now);
    let (pos, front) = (wish.pos, wish.front);
    let Some((form, saved)) = there(host, pos).zip(kept(host, pos)) else {
        if now - since > PATIENCE {
            *asked = None;
        }
        return;
    };
    *asked = None;
    drop(asked);
    let side = Side::of(&saved, front);
    let read = |line: &Tag| host.text_from_nbt(line).ok().flatten().and_then(|text| host.text_string(&text).ok()).unwrap_or_default();
    let lines: [String; 4] = std::array::from_fn(|at| read(&side.lines[at]));
    let mut edit = TextEdit::new(usize::MAX);
    edit.set_value(&lines[0]);
    // The window that is open closes first, and sends what was written there.
    end(host);
    if host.mod_screen_open(crate::ID) {
        *opened() = Some(Open { pos, front, side, form, lines, line: 0, edit, since: now, closes: false });
    } else {
        // Nobody can write now, so the sign is given back.
        sign::send(host, pos, front, lines);
    }
}

/// `removed`: what was written is sent.
fn end(host: &mut dyn ClientHost) {
    let Some(open) = opened().take() else { return };
    sign::send(host, open.pos, open.front, open.lines);
}

/// Before every frame.
pub fn frame(host: &mut dyn ClientHost) {
    begin(host);
    let Some((pos, closes)) = opened().as_ref().map(|open| (open.pos, open.closes)) else { return };
    if host.mod_screen() != Some(crate::ID) {
        end(host);
        return;
    }
    let near = host.local_player().is_some_and(|player| sign::near(host, player, pos));
    if closes || !near || there(host, pos).is_none() {
        end(host);
        host.mod_screen_close(crate::ID);
    }
}

/// A side as it is seen while somebody writes on it: every letter shows on the sign at once.
pub fn typed(pos: [i32; 3], front: bool, mut side: Side) -> Side {
    if let Some(open) = opened().as_ref().filter(|open| open.pos == pos && open.front == front) {
        side.lines = open.lines.each_ref().map(|line| Tag::String(line.as_str().into()));
    }
    side
}

fn with<R>(host: &dyn ClientHost, act: impl FnOnce(&mut Open) -> R) -> Option<R> {
    if host.mod_screen() != Some(crate::ID) {
        return None;
    }
    opened().as_mut().map(act)
}

/// `TextFieldHelper`: a line that would get too wide stays as it is.
fn write(host: &dyn ClientHost, open: &mut Open, change: impl FnOnce(&mut TextEdit)) {
    let before = open.edit.clone();
    change(&mut open.edit);
    if open.edit.value != before.value && wide(host, &open.edit.value) > open.form.line()[1] {
        open.edit = before;
    }
    open.lines[open.line].clone_from(&open.edit.value);
}

fn wide(host: &dyn ClientHost, line: &str) -> i32 {
    host.text_width(&Text::literal(line)).unwrap_or(0)
}

pub fn typed_char(host: &dyn ClientHost, c: char) -> Flow {
    let done = with(host, |open| write(host, open, |edit| edit.insert_text(c.encode_utf8(&mut [0; 4]))));
    if done.is_some() { Flow::Cancel } else { Flow::Continue }
}

pub fn key(host: &dyn ClientHost, key: &str, modifiers: u32) -> Flow {
    let Some(key) = key.strip_prefix("key.keyboard.").filter(|key| *key != "escape") else { return Flow::Continue };
    let (shift, ctrl) = (modifiers & 1 != 0, modifiers & (2 | 8) != 0);
    let done = with(host, |open| {
        let to = match key {
            "up" => Some(open.line + 3),
            "down" | "enter" | "keypad.enter" => Some(open.line + 1),
            _ => None,
        };
        if let Some(line) = to {
            open.line = line % 4;
            open.edit.set_value(&open.lines[open.line]);
            return;
        }
        let edits = match key {
            "backspace" => Some(EditKey::Backspace),
            "delete" => Some(EditKey::Delete),
            "left" => Some(EditKey::Left),
            "right" => Some(EditKey::Right),
            "home" => Some(EditKey::Home),
            "end" => Some(EditKey::End),
            "a" if ctrl => Some(EditKey::SelectAll),
            _ => None,
        };
        if let Some(edits) = edits {
            write(host, open, |edit| {
                edit.key(edits, ctrl, shift);
            });
        } else if ctrl && key == "v" {
            let text = copied(host);
            write(host, open, |edit| edit.insert_text(&text));
        } else if ctrl && (key == "c" || key == "x") {
            copy(host, &open.edit.selected_text());
            if key == "x" {
                write(host, open, |edit| edit.insert_text(""));
            }
        }
    });
    if done.is_some() { Flow::Cancel } else { Flow::Continue }
}

#[cfg(not(target_arch = "wasm32"))]
fn copied(host: &dyn ClientHost) -> String {
    host.clipboard_text().unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn copy(host: &dyn ClientHost, text: &str) {
    host.set_clipboard_text(text);
}

// Horizon's check of the source also builds for WebAssembly, where a mod has no clipboard. The game never runs that.
#[cfg(target_arch = "wasm32")]
fn copied(_: &dyn ClientHost) -> String {
    String::new()
}

#[cfg(target_arch = "wasm32")]
fn copy(_: &dyn ClientHost, _: &str) {}

fn done_at([wide, high]: [f32; 2]) -> [f32; 4] {
    let (x, y) = (wide as i32 / 2 - 100, high as i32 / 4 + 144);
    [x, y, DONE[0], DONE[1]].map(|v| v as f32)
}

fn within([x, y, w, h]: [f32; 4], [at_x, at_y]: [f32; 2]) -> bool {
    (x..x + w).contains(&at_x) && (y..y + h).contains(&at_y)
}

pub fn press(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> Flow {
    let [.., wide, high] = screen.rect;
    let Some(over) = with(host, |open| {
        let over = button == 0 && within(done_at([wide, high]), screen.mouse);
        open.closes |= over;
        over
    }) else {
        return Flow::Continue;
    };
    if over {
        let _ = host.play_local_sound(&SoundPlay::ui("minecraft:ui.button.click").with_volume(0.25), 0);
    }
    Flow::Cancel
}

pub fn draw(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    let mouse = event.screen.mouse;
    let draw = &mut *event.draw;
    let size = draw.size();
    let now = host.millis() as i64;
    let shown = with(host, |open| {
        let blink = (now - open.since) / 50 / 6 % 2 == 0;
        (open.pos, open.form, open.side.colors()[0], open.lines.clone(), open.line, open.edit.clone(), blink)
    });
    let Some((pos, form, color, lines, line, edit, blink)) = shown else { return };
    draw.fill_gradient([0.0, 0.0, size[0], size[1]], 0xC010_1010, 0xD010_1010);
    let middle = (size[0] as i32 / 2) as f32;
    let title = host.translate(if form.hanging { "hanging_sign.edit" } else { "sign.edit" }).unwrap_or_default();
    let long = draw.text_width(&title) as i32;
    draw.text(&title, [middle - (long / 2) as f32, 40.0], 0xFFFF_FFFF, true);
    picture(host, draw, pos, form, middle);

    let [high, _] = form.line();
    let (top, scale) = if form.hanging { (125.0, 1.0) } else { (90.0, LETTERS) };
    let color = 0xFF00_0000 | color;
    // The game puts the letters in the exact middle, half a dot further when the window is an odd number wide.
    let centre = (size[0] as i32) as f32 / 2.0;
    let place = |x: i32, y: i32| [centre + x as f32 * scale, top + y as f32 * scale];
    let cut = |upto: usize| wide(host, &edit.value.chars().take(upto).collect::<String>());
    for (at, text) in lines.iter().enumerate() {
        let (x, y) = (-wide(host, text) / 2, at as i32 * high - 2 * high);
        draw.text_scaled(text, place(x, y), color, false, scale);
        if at != line {
            continue;
        }
        let end = edit.value.chars().count();
        let here = x + cut(edit.cursor.min(end));
        if blink && edit.cursor >= end {
            draw.text_scaled("_", place(here, y), color, false, scale);
        }
    }
    let y = line as i32 * high - 2 * high;
    let x = -wide(host, &edit.value) / 2;
    let end = edit.value.chars().count();
    let bar = |from: i32, to: i32, y: i32, high: i32| {
        let [left, top] = place(from, y);
        [left, top, (to - from) as f32 * scale, high as f32 * scale]
    };
    if blink && edit.cursor < end {
        let here = x + cut(edit.cursor);
        draw.fill(bar(here, here + 1, y - 1, high + 1), color);
    }
    let (from, to) = (edit.cursor.min(edit.highlight).min(end), edit.cursor.max(edit.highlight).min(end));
    if from != to {
        // The game turns the colours round here, which a mod can't: the same blue, with the letters over it in white.
        let (left, right) = (x + cut(from), x + cut(to));
        draw.fill(bar(left, right, y, high), 0xFF00_00FF);
        let chosen: String = edit.value.chars().skip(from).take(to - from).collect();
        draw.text_scaled(&chosen, place(left, y), 0xFFFF_FFFF, false, scale);
    }

    let done = done_at(size);
    let over = within(done, mouse);
    if over {
        draw.request_cursor(CursorShape::PointingHand);
    }
    let _ = draw.widget_button(done, &Text::translate("gui.done", vec![]), true, over);
}

/// `extractSignBackground`: the sign itself, turned so that its front is seen.
fn picture(host: &dyn ClientHost, draw: &mut dyn DrawContext, pos: [i32; 3], form: Form, middle: f32) {
    let Some(state) = host.client_session().client_level().and_then(|level| level.block_state(host, pos)) else { return };
    let Some((number, own)) = states::known(state).filter(|_| block_of(host, state).is_some()) else { return };
    let Some(look) = store::get(pos) else { return };
    let Some(drawn) = item::placed(number, own, &look) else { return };
    let (top, bottom, scale) = match (form.hanging, form.wall) {
        (true, _) => (70.0, 147.0, BIG * 1.15),
        (false, true) => (65.0, 139.0, BIG * 1.5),
        (false, false) => (66.0, 170.0, BIG * 1.5),
    };
    saw_screen::in_window(draw, &drawn, [middle - 48.0, top, middle + 48.0, bottom], [form.turned + 180.0, 0.0, scale], [0.5, 0.55, 0.5]);
}
