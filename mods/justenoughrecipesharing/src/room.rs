//! Where a shared recipe is in the chat (`ChatComponentMixin`, `ClientDrawRecipeInChat`, `ClientChatRecipeInteraction`).
//!
//! All places are in the chat's own pixels, as in the original: they grow with the Chat Text Size setting, and start 4 of them from
//! the left of the screen.
use crate::message::{Id, Row};

/// The chat fades away in so many ticks.
const FADED: f32 = 200.0;
/// `Font.width(" ")`.
const SPACE: i32 = 4;
/// Room between the recipe and what is above it.
const PADDING: i32 = 4;

/// How the player set the chat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chat {
    /// Chat Text Size, 0 to 1.
    pub scale: f32,
    /// `ChatComponent.getWidth`, in pixels of the screen.
    pub width: i32,
    /// `ChatComponent.getHeight`, the same.
    pub height: i32,
    /// `getLineHeight`.
    pub line: i32,
    /// From the top of a line's text down to the bottom of the line.
    pub text: i32,
}

impl Chat {
    /// From the settings, each 0 to 1 but the last.
    pub fn new(scale: f32, width: f32, height: f32, line_spacing: f32) -> Self {
        // The game keeps these with fewer digits than Java does, and 0.7 of the height has to be 112 pixels, not 111.
        let java = |setting: f32| setting.to_string().parse().unwrap_or(f64::from(setting));
        let (width, height, line_spacing) = (java(width), java(height), java(line_spacing));
        Self {
            scale,
            width: (width * 280.0 + 40.0).floor() as i32,
            height: (height * 160.0 + 20.0).floor() as i32,
            line: (9.0 * (line_spacing + 1.0)) as i32,
            text: (8.0 * (line_spacing + 1.0) - 4.0 * line_spacing + 0.5).floor() as i32,
        }
    }
    /// What of the chat shows, on a screen this high: left, top, right and bottom. A recipe is cut off there. The original forgets that
    /// the width is in other pixels, so with a smaller text size a wide recipe is cut off too soon.
    pub fn clip(&self, screen: i32) -> [i32; 4] {
        let bottom = ((screen - 40) as f32 / self.scale).floor() as i32;
        [-SPACE, bottom - (self.height as f32 / self.scale).floor() as i32, self.width + SPACE, bottom]
    }
    /// Where a place on the screen is in the chat's own pixels.
    pub fn inside(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        [x / f64::from(self.scale) - 4.0, y / f64::from(self.scale)]
    }
}

/// How many empty lines a recipe of this height needs below its message.
pub fn lines(height: i32, line: i32) -> usize {
    ((height + PADDING) as f32 / line as f32).ceil().max(0.0) as usize
}

/// Whether a line that came at tick `added` can still be seen while the chat is closed.
pub fn shows(added: u64, now: f32) -> bool {
    now.floor() - (added as f32) < FADED
}

/// The recipes to draw, and the left top corner of each: every one once, at the highest of its lines that shows. `rows` are those lines
/// from the top of the chat down, each with the top of its text. `height` is that of a recipe that is still kept.
///
/// A recipe ends 4 pixels above the bottom of its lowest line. The original counts 9 pixels a line whatever Line Spacing is, and so puts
/// it over the name of who shared it. Repaired, as the pack owner wanted (PORT.md B24). Without line spacing it's the same place.
pub fn places(chat: &Chat, rows: impl IntoIterator<Item = (Row, i32)>, mut height: impl FnMut(Id) -> Option<i32>) -> Vec<(Id, [i32; 2])> {
    let mut seen = Vec::new();
    let mut places = Vec::new();
    for (row, top) in rows {
        if seen.contains(&row.recipe) {
            continue;
        }
        seen.push(row.recipe);
        if let Some(height) = height(row.recipe) {
            places.push((row.recipe, [SPACE, top + row.from_bottom as i32 * chat.line + chat.text - PADDING - height]));
        }
    }
    places
}

/// The recipe at a place, of these with their left, top, width and height. The last drawn counts first.
pub fn hit(drawn: &[(Id, [i32; 4])], [mx, my]: [f64; 2]) -> Option<Id> {
    let on = |[x, y, w, h]: [i32; 4]| mx >= f64::from(x) && mx < f64::from(x + w) && my >= f64::from(y) && my < f64::from(y + h);
    drawn.iter().rev().find(|(_, area)| on(*area)).map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: Chat = Chat { scale: 1.0, width: 320, height: 180, line: 9, text: 8 };

    #[test]
    fn the_usual_settings_give_the_usual_chat() {
        assert_eq!(Chat::new(1.0, 1.0, 1.0, 0.0), USUAL);
        assert_eq!(Chat::new(1.0, 1.0, 70.0 / 160.0, 0.0).height, 90);
        assert_eq!(Chat::new(1.0, 1.0, 1.0, 0.5).line, 13);
        assert_eq!([0.0, 0.5, 1.0].map(|spacing| Chat::new(1.0, 1.0, 1.0, spacing).text), [8, 10, 12]);
    }

    #[test]
    fn a_recipe_gets_as_many_lines_as_it_needs() {
        for (height, line, needs) in [(54, 9, 7), (50, 9, 6), (51, 9, 7), (54, 18, 4), (0, 9, 1)] {
            assert_eq!(lines(height, line), needs, "{height} {line}");
        }
    }

    #[test]
    fn a_recipe_stands_over_its_lines_and_once_only() {
        let row = |recipe, from_bottom| Row { recipe, from_bottom, added: 0 };
        // Seven lines below a message whose lowest line has its text at 192.
        let rows = (0..7).rev().map(|up| (row(1, up), 192 - up as i32 * 9));
        assert_eq!(places(&USUAL, rows, |_| Some(54)), [(1, [4, 142])]);
        // Scrolled half out of the chat at the top: the same place.
        let rows = (0..3).rev().map(|up| (row(1, up), 192 - up as i32 * 9));
        assert_eq!(places(&USUAL, rows, |_| Some(54)), [(1, [4, 142])]);
        // One that isn't kept any more leaves its lines empty.
        let rows = [(row(1, 0), 100), (row(2, 0), 109)];
        assert_eq!(places(&USUAL, rows, |id| (id == 2).then_some(20)), [(2, [4, 93])]);
    }

    /// Also when only some of its lines show.
    #[test]
    fn a_recipe_stands_below_its_message_with_any_line_spacing() {
        for spacing in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let chat = Chat::new(1.0, 1.0, 1.0, spacing);
            for height in [20, 54, 93] {
                let needs = lines(height, chat.line);
                for visible in 1..=needs {
                    let rows = (0..visible).rev().map(|up| (Row { recipe: 1, from_bottom: up, added: 0 }, 200 - up as i32 * chat.line - chat.text));
                    let at = places(&chat, rows, |_| Some(height));
                    assert_eq!(at, [(1, [4, 196 - height])], "{spacing}");
                    assert!(at[0].1[1] >= 200 - needs as i32 * chat.line, "not over the message: {spacing} {height}");
                }
            }
        }
    }

    #[test]
    fn what_doesnt_fit_the_chat_is_cut_off() {
        assert_eq!(USUAL.clip(240), [-4, 20, 324, 200]);
        assert_eq!(Chat { scale: 0.5, ..USUAL }.clip(240), [-4, 40, 324, 400]);
    }

    #[test]
    fn a_closed_chat_shows_a_message_for_ten_seconds() {
        assert!(shows(100, 100.0) && shows(100, 299.9));
        assert!(!shows(100, 300.0));
    }

    #[test]
    fn a_click_finds_the_recipe_drawn_last() {
        let drawn = [(1, [0, 100, 50, 50]), (2, [0, 140, 50, 50])];
        assert_eq!(hit(&drawn, [10.0, 110.0]), Some(1));
        assert_eq!(hit(&drawn, [10.0, 145.0]), Some(2));
        assert_eq!(hit(&drawn, [50.0, 145.0]), None);
        assert_eq!(hit(&drawn, [49.9, 189.9]), Some(2));
        assert_eq!(Chat { scale: 0.5, ..USUAL }.inside([10.0, 60.0]), [16.0, 120.0]);
    }
}
