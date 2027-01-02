//! Drawing the list screen and handing it the mouse and the keys. What they do is in `list`.
//! Shares its code with our Nature's Compass, by the same maker, which had it first.
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use mod_api::client::widgets::{TextField, WidgetId, Widgets};
use mod_api::{
    ClientHost, CursorShape, DrawContext, Flow, Hand, ItemStack, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, SoundPlay, ToServer,
};

use crate::compass::{self, STRUCTURE_ID};
use crate::list::{Act, BUTTONS, Done, Part, Purse, ROW, Screen, Way};
use crate::names::{Known, Row, say};
use crate::server::{GoThere, News, SearchFor, SearchNext};
use crate::{ID, compass_in_hand, spoken};

/// The player's own game, for what the list and the lines tell.
pub struct Mine<'a>(pub &'a dyn ClientHost);

impl Known for Mine<'_> {
    fn text(&self, key: &str) -> Option<String> {
        self.0.translate(key)
    }
    fn mod_name(&self, id: &str) -> Option<String> {
        let mods = self.0.mods();
        mods.get(id).map(|_| mods.display_name(id).to_owned())
    }
}

struct Open {
    list: Screen,
    boxes: Widgets,
    text: WidgetId,
    /// What the player asked for, done before the next frame: input may only look.
    asked: Vec<Act>,
}

#[derive(Default)]
pub struct Ui {
    pub search: OnceLock<ToServer<SearchFor>>,
    pub next: OnceLock<ToServer<SearchNext>>,
    pub teleport: OnceLock<ToServer<GoThere>>,
    open: Mutex<Option<Open>>,
    /// The last the server told, and whether a screen has yet to show it.
    news: Mutex<(News, bool)>,
    /// The compass this player just emptied by crouching, as it still looks until the server's empty one comes.
    emptied: Mutex<Option<ItemStack>>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn rows(host: &dyn ClientHost, news: &News) -> Vec<Row> {
    news.structures.iter().map(|structure| Row::new(&Mine(host), structure)).collect()
}

fn purse(host: &dyn ClientHost, news: &News) -> Purse {
    let experience = host.local_player().and_then(|player| player.experience(host));
    Purse { levels: experience.map_or(0, |experience| experience.level), infinite: news.infinite_xp }
}

/// `Font.width`.
fn width(draw: &dyn DrawContext, text: &str) -> i32 {
    draw.text_width(text).ceil() as i32
}

/// `getBackgroundColor`.
fn shade(active: bool, hovered: bool) -> u32 {
    let state: f32 = match (active, hovered) {
        (false, _) => 5.0,
        (true, true) => 3.0,
        (true, false) => 2.0,
    };
    let color = (255.0 * (state / 2.0 * 0.9 + 0.1)) as i32;
    ((color / 2) as u32) << 24
}

/// The words on a button.
fn ink(active: bool) -> u32 {
    if active { 0xFFFF_FFFF } else { 0xFFA0_A0A0 }
}

fn floats(rect: [i32; 4]) -> [f32; 4] {
    rect.map(|side| side as f32)
}

/// Where the letters of the search box are.
fn inside([x, y, width, _]: [i32; 4]) -> [f32; 4] {
    floats([x + 4, y + 6, width - 8, 8])
}

impl Ui {
    /// `GuiWrapper.openGUI`.
    pub fn open(&self, host: &mut dyn ClientHost) {
        let Some(stack) = compass_in_hand(host) else { return };
        let found = (compass::state(&stack) == Some(compass::FOUND)).then(|| stack.get(&STRUCTURE_ID)).flatten();
        let list = {
            let news = lock(&self.news);
            // The window's size comes with the first frame.
            Screen::new([0, 0], rows(host, &news.0), found, purse(host, &news.0), news.0.can_teleport, news.0.max_next_searches > 0)
        };
        let mut boxes = Widgets::new();
        let mut field = TextField::new(inside(list.rect(Part::Box)), 32);
        field.bordered = false;
        field.message = say(&Mine(host), "string.explorerscompass.search");
        let text = boxes.add_text_field(field);
        *lock(&self.open) = Some(Open { list, boxes, text, asked: Vec::new() });
        host.mod_screen_open(ID);
    }

    /// The server's answer to opening the list.
    pub fn told(&self, news: News) {
        *lock(&self.news) = (news, true);
    }

    /// In Java the player's own game empties the compass too, at once. A mod can't change an item there, so it is taken for an
    /// empty one instead.
    pub fn empty(&self, stack: &ItemStack) {
        *lock(&self.emptied) = Some(stack.clone());
    }

    pub fn is_emptied(&self, stack: &ItemStack) -> bool {
        lock(&self.emptied).as_ref() == Some(stack)
    }

    fn is_open(host: &dyn ClientHost) -> bool {
        host.mod_screen() == Some(ID)
    }

    /// Twenty times a second.
    pub fn tick(&self, host: &mut dyn ClientHost) {
        // Once the server's own answer is there, nothing has to be hidden any more.
        let mut emptied = lock(&self.emptied);
        if emptied.is_some() && ![Hand::Main, Hand::Off].iter().any(|hand| host.local_held_stack(*hand) == *emptied) {
            *emptied = None;
        }
        drop(emptied);
        let mut open = lock(&self.open);
        if !Self::is_open(host) {
            *open = None;
            return;
        }
        let Some(open) = open.as_mut() else { return };
        open.list.tick();
        let mut news = lock(&self.news);
        if std::mem::take(&mut news.1) {
            let news = &news.0;
            open.list.news(rows(host, news), purse(host, news), news.can_teleport, news.max_next_searches > 0);
            open.focus(host);
        }
        open.list.purse = purse(host, &news.0);
    }

    /// Before each frame: what the player asked for.
    pub fn frame(&self, host: &mut dyn ClientHost) {
        let asked = match lock(&self.open).as_mut() {
            Some(open) => std::mem::take(&mut open.asked),
            None => return,
        };
        let Some(act) = asked.into_iter().next() else { return };
        host.mod_screen_close(ID);
        let sent = match act {
            Act::Search(structure) => self.search.get().map(|to| to.send(host, &SearchFor { structure, is_group: false })),
            Act::Group(structure) => self.search.get().map(|to| to.send(host, &SearchFor { structure, is_group: true })),
            Act::Next => self.next.get().map(|to| to.send(host, &SearchNext {})),
            Act::Teleport => self.teleport.get().map(|to| to.send(host, &GoThere {})),
            Act::Nothing | Act::Box | Act::Close => None,
        };
        if let Some(Err(error)) = sent {
            say!("[{ID}] the server didn't get that: {error:?}");
        }
    }

    pub fn press(&self, host: &dyn ClientHost, event: &ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        self.with(host, |open| {
            let [x, y] = event.screen.mouse;
            let done = open.list.click([f64::from(x), f64::from(y)], event.button, host.millis());
            open.focus(host);
            if done.act == Act::Box {
                // The box takes clicks in its border too.
                let [left, top, wide, high] = inside(open.list.rect(Part::Box));
                let at = [x.clamp(left, left + wide - 0.1), y.clamp(top, top + high - 0.1)];
                open.boxes.mouse_pressed(host, at, event.button, event.modifiers);
            }
            open.done(host, done);
            true
        })
    }

    pub fn release(&self, host: &dyn ClientHost, event: &ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
        self.with(host, |open| {
            open.list.release(event.button);
            open.boxes.mouse_released(event.button);
            true
        })
    }

    pub fn drag(&self, host: &dyn ClientHost, event: &ScreenMouseDraggedPreEvent<'_>) -> Flow {
        self.with(host, |open| {
            let at = event.screen.mouse;
            if open.list.drag(at.map(f64::from), f64::from(event.delta[1]), event.button) {
                open.boxes.mouse_dragged(host, at, event.button);
            }
            true
        })
    }

    pub fn wheel(&self, host: &dyn ClientHost, event: &ScreenMouseScrolledPreEvent<'_>) -> Flow {
        self.with(host, |open| {
            open.list.wheel(event.scroll[1]);
            true
        })
    }

    /// Escape is left to the game, which closes the screen.
    pub fn key(&self, host: &dyn ClientHost, event: &ScreenKeyPressedPreEvent<'_>) -> Flow {
        self.with(host, |open| {
            let key = event.key.trim_start_matches("key.keyboard.");
            if key == "escape" {
                return false;
            }
            let boxed = open.list.focus() == Some(Part::Box);
            // The box has no use for Enter.
            let enter = matches!(key, "enter" | "keypad.enter" | "space");
            if boxed && key != "tab" && !enter && open.boxes.key_pressed(host, event.key, event.modifiers).handled() {
                open.filter();
                return true;
            }
            if enter && !boxed {
                let done = open.list.enter();
                let taken = done.taken;
                open.done(host, done);
                return taken;
            }
            match key {
                "tab" => open.list.tab(event.modifiers & 1 == 0),
                "up" => open.list.arrow(Way::Up),
                "down" => open.list.arrow(Way::Down),
                "left" => open.list.arrow(Way::Left),
                "right" => open.list.arrow(Way::Right),
                _ if !boxed => return false,
                _ => {}
            }
            open.focus(host);
            if open.list.focus() == Some(Part::Box) {
                open.filter();
            }
            true
        })
    }

    pub fn typed(&self, host: &dyn ClientHost, event: &ScreenCharTypedPreEvent<'_>) -> Flow {
        self.with(host, |open| {
            let boxed = open.list.focus() == Some(Part::Box);
            if boxed {
                open.boxes.char_typed(host, event.c);
                open.filter();
            }
            boxed
        })
    }

    /// Lets the open screen take an input. `take` says whether it did.
    fn with(&self, host: &dyn ClientHost, take: impl FnOnce(&mut Open) -> bool) -> Flow {
        let mut open = lock(&self.open);
        match open.as_mut() {
            Some(open) if Self::is_open(host) => {
                if take(open) {
                    Flow::Cancel
                } else {
                    Flow::Continue
                }
            }
            _ => Flow::Continue,
        }
    }

    pub fn draw(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if !Self::is_open(host) {
            return;
        }
        let mut open = lock(&self.open);
        let Some(open) = open.as_mut() else { return };
        let size = event.draw.size();
        if open.list.resize(size.map(|side| side as i32)) {
            if let Some(field) = open.boxes.text_field_mut(open.text) {
                field.set_value("");
                field.rect = inside(open.list.rect(Part::Box));
            }
            // The box is empty again, so the list shows everything again.
            if open.list.filtered() {
                open.filter();
            }
            open.focus(host);
        }
        event.draw.blur_behind();
        event.draw.draw_menu_background([0.0, 0.0, size[0], size[1]], true);
        open.draw(host, &mut *event.draw, event.screen.mouse);
    }
}

impl Open {
    fn done(&mut self, host: &dyn ClientHost, done: Done) {
        for _ in 0..done.clicks {
            host.play_local_sound(&SoundPlay::ui("minecraft:ui.button.click").with_volume(0.25), 0);
        }
        if !matches!(done.act, Act::Nothing | Act::Box) {
            self.asked.push(done.act);
        }
    }

    /// The box blinks its caret when the list says it has the focus.
    fn focus(&mut self, host: &dyn ClientHost) {
        let boxed = (self.list.focus() == Some(Part::Box)).then_some(self.text);
        if self.boxes.focused() != boxed {
            self.boxes.set_focus(host, boxed);
        }
    }

    fn filter(&mut self) {
        let text = self.boxes.text_field(self.text).map(|field| field.value().to_owned());
        self.list.filter(&text.unwrap_or_default());
    }

    fn draw(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        let known = Mine(host);
        let list = &self.list;
        let pointer = mouse.map(f64::from);
        for part in BUTTONS.into_iter().filter(|&part| list.visible(part)) {
            let rect = list.rect(part);
            let (active, over) = (list.active(part), list.over(part, pointer));
            draw.fill(floats(rect), shade(active, over));
            let label = list.label(&known, part);
            let x = rect[0] + rect[2] / 2 - width(draw, &label) / 2;
            draw.text(&label, [x as f32, (rect[1] + 6) as f32], ink(active), true);
            if over {
                draw.request_cursor(if active { CursorShape::PointingHand } else { CursorShape::NotAllowed });
            }
        }
        let rect = list.rect(Part::Box);
        draw.fill(floats(rect), shade(true, false));
        if list.over(Part::Box, pointer) {
            draw.request_cursor(CursorShape::Ibeam);
        }
        let empty = self.boxes.text_field(self.text).is_some_and(|field| field.value().is_empty());
        if empty && list.focus() != Some(Part::Box) {
            let hint = list.label(&known, Part::Box);
            let [x, y, ..] = inside(rect);
            draw.text(&hint, [x, y], 0xFF55_5555, true);
        }
        if let Err(error) = self.boxes.draw(draw, host, mouse) {
            say!("[{ID}] the search box: {error:?}");
        }
        let clipped = draw.push_clip(floats(list.rect(Part::List))).is_ok();
        for (row, top, selected) in list.rows_in_sight() {
            draw.fill(floats([list.row_left(), top, ROW[0], ROW[1]]), shade(list.enabled(row), selected));
        }
        for (row, top, _) in list.rows_in_sight() {
            draw_row(&known, draw, list, row, top);
        }
        if clipped {
            let _ = draw.pop_clip();
        }
        if let Some([track, handle]) = list.bar() {
            draw.fill(floats(track), shade(false, false));
            draw.fill(floats(handle), shade(true, true));
        }
        let title = say(&known, "string.explorerscompass.selectStructure");
        let x = 65 - width(draw, &title) / 2;
        draw.text(&title, [x as f32, 15.0], 0xFFFF_FFFF, true);
        spoken::say(|| spoken::of(list, title, |part| list.label(&known, part), pointer));
    }
}

/// `StructureSearchEntry.extractContent`.
fn draw_row(known: &dyn Known, draw: &mut dyn DrawContext, list: &Screen, row: usize, top: i32) {
    let enabled = list.enabled(row);
    let left = list.row_left();
    let row = list.row(row);
    if row.levels > 0 {
        let picture = format!("container/enchanting_table/level_{}{}", row.levels.min(3), if enabled { "" } else { "_disabled" });
        draw.sprite(&picture, [0.0, 0.0, 16.0, 16.0], floats([left + ROW[0] - 35, top + 15, 20, 20]), None);
    }
    let [name, info] = if enabled { [0xFFFF_FFFF, 0xFF80_8080] } else { [0xFF80_8080, 0xFF55_5555] };
    let lines = [("source", &row.source), ("group", &row.group_name), ("dimension", &row.dimensions)];
    draw.text(&row.name, [(left + 5) as f32, (top + 3) as f32], name, true);
    for (i, (what, text)) in lines.into_iter().enumerate() {
        let text = format!("{}: {text}", say(known, &format!("string.explorerscompass.{what}")));
        draw.text(&text, [(left + 5) as f32, (top + 14 + 11 * i as i32) as f32], info, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_that_does_nothing_has_grey_words() {
        assert_eq!([ink(true), ink(false)], [0xFFFF_FFFF, 0xFFA0_A0A0]);
    }

    #[test]
    fn shades_are_the_originals() {
        assert_eq!([shade(true, false), shade(true, true), shade(false, false)], [0x7F00_0000, 0xB800_0000, 0x2B00_0000]);
    }
}
