//! `TickableTextList`: lines that appear letter by letter.
use mod_api::{ClientHost, GuiDraw, Text, TextFormError, VisualTextCharacter};

struct Line {
    text: Text,
    /// How many letters come in a tick.
    rate: f32,
}

pub struct TextList {
    lines: Vec<Line>,
    pub ticks: i32,
    /// Longer lines are broken.
    pub max_width: i32,
    pub line_spacing: i32,
    width: i32,
}

/// How many of `letters` have come, and the time that's left for the next ones.
fn come(letters: usize, rate: f32, mut left: f32) -> (usize, f32) {
    let mut come = 0;
    while come < letters {
        left -= 1.0 / rate;
        if left < 0.0 {
            break;
        }
        come += 1;
    }
    (come, left)
}

/// The letters as they stand, those that look the same together.
fn text_of(letters: &[VisualTextCharacter]) -> Text {
    let mut text = Text::literal("");
    for alike in letters.chunk_by(|a, b| a.style == b.style) {
        let letters: String = alike.iter().filter_map(|letter| char::from_u32(letter.scalar)).collect();
        text = text.append(Text::literal(letters).with_style(alike[0].style.clone()));
    }
    text
}

impl TextList {
    pub fn new(max_width: i32) -> Self {
        // `Font.lineHeight` is 9.
        Self { lines: Vec::new(), ticks: 0, max_width, line_spacing: 9 + 3, width: 0 }
    }

    fn measure(&mut self, host: &dyn ClientHost) -> Result<(), TextFormError> {
        let mut width = 0;
        for line in &self.lines {
            width = host.text_width(&line.text)?.max(width).min(self.max_width);
        }
        self.width = width;
        Ok(())
    }

    /// `rate` letters come in a tick; 1 is usual.
    pub fn add(&mut self, host: &dyn ClientHost, text: Text, rate: f32) -> Result<(), TextFormError> {
        self.lines.push(Line { text, rate: rate.max(0.01) });
        self.measure(host)
    }

    /// Adds to the last line, all of which then comes at this rate.
    pub fn go_on(&mut self, host: &dyn ClientHost, text: Text, rate: f32) -> Result<(), TextFormError> {
        let text = match self.lines.pop() {
            Some(last) => Text::literal("").append(last.text).append(text),
            None => text,
        };
        self.add(host, text, rate)
    }

    /// # Panics
    /// When there's no such line, as in Java.
    pub fn set(&mut self, host: &dyn ClientHost, line: usize, text: Text, rate: f32) -> Result<(), TextFormError> {
        self.lines[line] = Line { text, rate: rate.max(0.01) };
        self.measure(host)
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.ticks = 0;
    }

    pub fn tick(&mut self) {
        self.ticks += 1;
    }

    /// How wide the widest line is, and at most `max_width`.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// What there is to draw by now.
    pub fn draws(&self, host: &dyn ClientHost, at: [f32; 2], color: u32, shadow: bool) -> Result<Vec<GuiDraw>, TextFormError> {
        let mut draws = Vec::new();
        let mut left = self.ticks as f32;
        let mut row = 0;
        for line in &self.lines {
            for text in host.text_split(&line.text, self.max_width)? {
                let letters = host.text_visual_order(&text)?;
                let (shown, after) = come(letters.len(), line.rate, left);
                left = after;
                let text = if shown == letters.len() { text } else { text_of(&letters[..shown]) };
                if shown > 0 {
                    draws.push(GuiDraw::Text { text, x: at[0] as i32, y: (at[1] + (self.line_spacing * row) as f32) as i32, color, shadow });
                }
                row += 1;
            }
        }
        Ok(draws)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_take_their_time() {
        assert_eq!(come(5, 1.0, 3.0), (3, -1.0));
        assert_eq!(come(2, 1.0, 3.0), (2, 1.0));
        assert_eq!(come(9, 2.0, 3.0).0, 6);
        // Once the time is up nothing comes any more, and it only gets less.
        assert_eq!(come(5, 1.0, -1.0), (0, -2.0));
    }
}
