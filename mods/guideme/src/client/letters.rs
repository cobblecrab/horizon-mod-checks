//! How wide the letters of the game are, `MinecraftFontMetrics`. Each is asked once, until the resource packs change.
use crate::engine;
use crate::layout::Metrics;
use crate::style::{Font, Look};
use mod_api::ClientHost;
use std::cell::RefCell;
use std::collections::HashMap;

/// By letter, and whether it stands in the even font and is bold.
#[derive(Debug, Default)]
pub struct Letters(RefCell<HashMap<(u32, bool, bool), f32>>);

/// The letters of this moment, for laying out.
pub struct Measure<'a> {
    pub host: &'a dyn ClientHost,
    pub letters: &'a Letters,
}

pub fn font_name(font: Font) -> &'static str {
    match font {
        Font::Uniform => "minecraft:uniform",
        Font::Default => "minecraft:default",
    }
}

impl Letters {
    pub fn forget(&self) {
        self.0.borrow_mut().clear();
    }
}

impl Metrics for Measure<'_> {
    fn advance(&self, code: u32, look: &Look) -> f32 {
        let key = (code, look.font == Font::Uniform, look.bold);
        if let Some(known) = self.letters.0.borrow().get(&key) {
            return *known;
        }
        let (font, bold) = (font_name(look.font), look.bold);
        // The common letters come together: a page needs most of them.
        let mut codes: Vec<u32> = vec![code];
        if code < 0x80 {
            codes.extend(0x20..0x7F);
        }
        let asked = codes.clone();
        let wide = engine::ask(self.host, move |engine| engine.advances(&asked, font, bold));
        let mut known = self.letters.0.borrow_mut();
        for (code, wide) in codes.into_iter().zip(wide.unwrap_or_default()) {
            known.insert((code, key.1, key.2), wide);
        }
        *known.entry(key).or_insert(0.0)
    }

    fn line_height(&self, look: &Look) -> i32 {
        (9.0 * look.scale).ceil() as i32
    }
}

/// `RenderContext.getWidth`.
pub fn width(metrics: &dyn Metrics, text: &str, look: &Look) -> f32 {
    let wide: f64 = text
        .chars()
        .map(|sign| f64::from(metrics.advance(sign.into(), look)))
        .sum();
    wide as f32
}
