//! The box to type in what to search for, `EditBox`. The game has one for mods, but only in the size of its own interface,
//! and the guide can have another.
use super::brush::Brush;
use crate::color::Color;
use crate::layout::Metrics;
use crate::layout::rect::Rect;
use crate::style::{BASE, Font, Look};
use mod_api::client::widgets::{EditKey, TextEdit};
use mod_api::{ClientHost, Text};

/// The most it holds.
const MOST: usize = 32;
const COLOR: u32 = 0xFFE0_E0E0;

#[derive(Clone, Debug)]
pub struct Field {
    pub rect: Rect,
    pub edit: TextEdit,
    /// How many signs at the start are out of sight at the left.
    hidden: usize,
}

/// `Font.width` of the letters the game uses for its interface.
fn wide(metrics: &dyn Metrics, signs: &[char]) -> f32 {
    let look = Look {
        font: Font::Default,
        color: Color::Fixed(COLOR),
        ..BASE
    };
    signs
        .iter()
        .map(|sign| metrics.advance(u32::from(*sign), &look))
        .sum()
}

/// `plainSubstrByWidth`: how many signs fit from the start, or from the end.
fn fitting(metrics: &dyn Metrics, signs: &[char], room: i32, from_end: bool) -> usize {
    let mut used = 0.0;
    let mut fits = |sign: &&char| {
        used += wide(metrics, &[**sign]);
        used <= room as f32
    };
    if from_end {
        signs.iter().rev().take_while(&mut fits).count()
    } else {
        signs.iter().take_while(&mut fits).count()
    }
}

impl Field {
    pub fn new() -> Field {
        Field {
            rect: Rect::default(),
            edit: TextEdit::new(MOST),
            hidden: 0,
        }
    }

    pub fn text(&self) -> &str {
        &self.edit.value
    }

    pub fn set(&mut self, text: &str) {
        self.edit.set_value(text);
    }

    fn signs(&self) -> Vec<char> {
        self.edit.value.chars().collect()
    }

    /// `scrollTo` for the caret and for the other end of what is marked.
    pub fn follow(&mut self, metrics: &dyn Metrics) {
        let signs = self.signs();
        for place in [self.edit.cursor, self.edit.highlight] {
            self.hidden = self.hidden.min(signs.len());
            let last = self.hidden + fitting(metrics, &signs[self.hidden..], self.rect.w, false);
            if place == self.hidden {
                self.hidden =
                    self.hidden
                        .saturating_sub(fitting(metrics, &signs, self.rect.w, true));
            }
            if place > last {
                self.hidden += place - last;
            } else if place <= self.hidden {
                self.hidden = place;
            }
            self.hidden = self.hidden.min(signs.len());
        }
    }

    /// `findClickedPositionInText`.
    fn at(&self, x: f64, metrics: &dyn Metrics) -> usize {
        let signs = self.signs();
        let hidden = self.hidden.min(signs.len());
        let room = (x.floor() as i32 - self.rect.x).min(self.rect.w);
        hidden + fitting(metrics, &signs[hidden..], room, false)
    }

    pub fn press(&mut self, x: f64, double: bool, shift: bool, metrics: &dyn Metrics) {
        let at = self.at(x, metrics);
        if double {
            let (start, end) = self.edit.word_at(at);
            self.edit.set_cursor(start, false);
            self.edit.set_cursor(end, true);
        } else {
            self.edit.set_cursor(at, shift);
        }
        self.follow(metrics);
    }

    pub fn drag(&mut self, x: f64, metrics: &dyn Metrics) {
        let at = self.at(x, metrics);
        self.edit.set_cursor(at, true);
        self.follow(metrics);
    }

    /// False when it has no use for the key. `key` is the name without `key.keyboard.`.
    pub fn key(
        &mut self,
        host: &dyn ClientHost,
        key: &str,
        [shift, control, alt]: [bool; 3],
        metrics: &dyn Metrics,
    ) -> bool {
        // `isSelectAll`, `isCopy` and so on.
        let alone = control && !shift && !alt;
        let edit = match key {
            "backspace" => Some(EditKey::Backspace),
            "delete" => Some(EditKey::Delete),
            "left" => Some(EditKey::Left),
            "right" => Some(EditKey::Right),
            "home" => Some(EditKey::Home),
            "end" => Some(EditKey::End),
            "a" if alone => Some(EditKey::SelectAll),
            _ => None,
        };
        match (edit, key) {
            (Some(edit), _) => {
                self.edit.key(edit, control, shift);
            }
            (None, "c" | "x") if alone => {
                copy(host, &self.edit.selected_text());
                if key == "x" {
                    self.edit.insert_text("");
                }
            }
            (None, "v") if alone => {
                if let Some(text) = copied(host) {
                    self.edit.insert_text(&text);
                }
            }
            _ => return false,
        }
        self.follow(metrics);
        true
    }

    pub fn typed(&mut self, sign: char, metrics: &dyn Metrics) {
        self.edit.insert_text(sign.encode_utf8(&mut [0; 4]));
        self.follow(metrics);
    }

    /// `focused` is for how long, in thousandths of a second.
    pub fn paint(
        &self,
        brush: &mut Brush<'_>,
        metrics: &dyn Metrics,
        focused: Option<u64>,
        hint: Text,
    ) {
        let (rect, signs) = (self.rect, self.signs());
        let hidden = self.hidden.min(signs.len());
        let count = fitting(metrics, &signs[hidden..], rect.w, false);
        let shown = &signs[hidden..hidden + count];
        let width = |signs: &[char]| wide(metrics, signs).ceil() as i32;
        let line = |signs: &[char]| Text::literal(signs.iter().collect::<String>());
        let caret = self
            .edit
            .cursor
            .checked_sub(hidden)
            .filter(|at| *at <= count);
        let mut x = rect.x;
        if !shown.is_empty() {
            let half = &shown[..caret.unwrap_or(count)];
            brush.line(line(half), [x, rect.y], COLOR, true);
            x += width(half) + 1;
        }
        let long: usize = signs.iter().map(|sign| sign.len_utf16()).sum();
        let within = self.edit.cursor < signs.len() || long >= MOST;
        let mut at = x;
        if caret.is_none() {
            at = rect.x + if self.edit.cursor > hidden { rect.w } else { 0 };
        } else if within {
            at -= 1;
            x -= 1;
        }
        if let Some(caret) = caret.filter(|caret| *caret < count) {
            brush.line(line(&shown[caret..]), [x, rect.y], COLOR, true);
        }
        if shown.is_empty() && focused.is_none() {
            brush.line(hint, [x, rect.y], COLOR, true);
        }
        let other = self.edit.highlight.saturating_sub(hidden).min(count);
        if Some(other) != caret {
            let end = rect.x + width(&shown[..other]);
            let (a, b) = (at.min(rect.right()), (end - 1).min(rect.right()));
            let marked = Rect::new(a.min(b), rect.y - 1, (a - b).abs(), 11);
            brush.mark(marked);
        }
        let blinks = focused.is_some_and(|time| (time / 300).is_multiple_of(2));
        if blinks && caret.is_some() {
            if within {
                brush.fill(Rect::new(at, rect.y - 1, 1, 11), COLOR);
            } else {
                brush.line(Text::literal("_"), [at, rect.y], COLOR, true);
            }
        }
    }
}

// Only a native mod may ask for these. Horizon's check of the source also builds for WebAssembly, where they don't exist.
#[cfg(not(target_arch = "wasm32"))]
fn copy(host: &dyn ClientHost, text: &str) {
    host.set_clipboard_text(text);
}

#[cfg(target_arch = "wasm32")]
fn copy(_: &dyn ClientHost, _: &str) {}

#[cfg(not(target_arch = "wasm32"))]
fn copied(host: &dyn ClientHost) -> Option<String> {
    host.clipboard_text()
}

#[cfg(target_arch = "wasm32")]
fn copied(_: &dyn ClientHost) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::tests::Fixed;

    fn field(text: &str) -> Field {
        let mut field = Field::new();
        field.rect = Rect::new(16, 6, 50, 14);
        field.set(text);
        field.follow(&Fixed(10.0));
        field
    }

    #[test]
    fn it_follows_the_caret() {
        let mut field = field("0123456789");
        // Five fit.
        assert_eq!((field.hidden, field.edit.cursor), (5, 10));
        for _ in 0..5 {
            field.edit.key(EditKey::Left, false, false);
            field.follow(&Fixed(10.0));
        }
        // On the first sign that shows, a whole box more comes into sight.
        assert_eq!((field.hidden, field.edit.cursor), (0, 5));
        field.edit.key(EditKey::Home, false, false);
        field.follow(&Fixed(10.0));
        assert_eq!(field.hidden, 0);
    }

    #[test]
    fn the_mouse_sets_the_caret() {
        let mut field = field("one two");
        field.press(16.0, false, false, &Fixed(10.0));
        // Two were out of sight.
        assert_eq!(field.edit.cursor, 2);
        field.press(39.0, false, false, &Fixed(10.0));
        assert_eq!(field.edit.cursor, 2 + field.hidden);
        field.press(39.0, true, false, &Fixed(10.0));
        assert_eq!(field.edit.selected_text(), "one ");
        field.drag(1000.0, &Fixed(10.0));
        assert!(field.edit.selected_text().starts_with("one"));
    }
}
