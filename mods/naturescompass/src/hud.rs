//! What the compass in your hand tells, in a corner of the screen (`NaturesCompassOverlay`).
use crate::biomes::{Known, name, say};
use crate::parts::{self, BIOME_ID, DISPLAY_COORDS, FOUND_X, FOUND_Z, SAMPLES, SEARCH_RADIUS};
use crate::settings;
use mod_api::{DrawContext, ItemStack};

/// `getDistanceToBiome`, over the ground.
pub fn distance(from: [i32; 3], x: i32, z: i32) -> i32 {
    let [dx, dz] = [from[0] - x, from[2] - z].map(f64::from);
    ((dx * dx + dz * dz) as f32).sqrt() as i32
}

/// The headings with what is under each. The game gives an empty line between two of them.
pub fn lines(known: &dyn Known, stack: &ItemStack, at: [i32; 3]) -> Vec<[String; 2]> {
    let state = match parts::state(stack) {
        Some(parts::SEARCHING) => "searching",
        Some(parts::FOUND) => "found",
        Some(parts::NOT_FOUND) => "notFound",
        _ => return Vec::new(),
    };
    let text = |key: &str| say(known, &format!("string.naturescompass.{key}"));
    let number = |which| parts::number(stack, which);
    let biome = stack.get(&BIOME_ID).unwrap_or_default();
    let mut lines = vec![[text("status"), text(state)], [text("biome"), name(known, &biome)]];
    if state != "found" {
        lines.push([text("radius"), number(&SEARCH_RADIUS).to_string()]);
    } else if stack.get(&DISPLAY_COORDS).unwrap_or(false) {
        let (x, z) = (number(&FOUND_X), number(&FOUND_Z));
        lines.push([text("coordinates"), format!("{x}, {z}")]);
        lines.push([text("distance"), distance(at, x, z).to_string()]);
    }
    if state == "notFound" {
        lines.push([text("samples"), number(&SAMPLES).to_string()]);
    }
    lines
}

pub fn draw(draw: &mut dyn DrawContext, lines: &[[String; 2]]) {
    let settings = settings::client();
    let width = draw.size()[0];
    for (i, pair) in lines.iter().enumerate() {
        for (j, (text, color)) in pair.iter().zip([0xFFFF_FFFF, 0xFFAA_AAAA]).enumerate() {
            let line = (i * 3 + j) as i32 + settings.overlay_line_offset;
            let x = if settings.overlay_side == settings::Side::Right { width.floor() - 7.0 - draw.text_width(text).ceil() } else { 7.0 };
            draw.text(text, [x, (7 + line * 9) as f32], color, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_is_cut_off() {
        assert_eq!(distance([0, 90, 0], 3, 4), 5);
        assert_eq!(distance([0, 0, 0], 100, 1), 100);
        assert_eq!(distance([-5, 0, -5], -5, -4), 1);
        assert_eq!(distance([30_000_000, 0, 0], -30_000_000, 0), 60_000_000);
    }
}
