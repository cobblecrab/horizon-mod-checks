//! What the compass in your hand tells, in a corner of the screen (`ExplorersCompassOverlay`).
//! Shares its code with our Nature's Compass, by the same maker, which had it first.
use mod_api::{DrawContext, ItemStack};

use crate::compass::{self, DISPLAY_COORDS, FOUND_X, FOUND_Z, SEARCH_RADIUS, STRUCTURE_ID};
use crate::names::{self, Known, say};
use crate::settings;

/// `getHorizontalDistanceToLocation`, over the ground.
pub fn distance(from: [i32; 3], x: i32, z: i32) -> i32 {
    let [dx, dz] = [from[0] - x, from[2] - z].map(f64::from);
    ((dx * dx + dz * dz) as f32).sqrt() as i32
}

/// The headings with what is under each. The game gives an empty line between two of them.
pub fn lines(known: &dyn Known, stack: &ItemStack, at: [i32; 3]) -> Vec<[String; 2]> {
    let state = match compass::state(stack) {
        Some(compass::SEARCHING) => "searching",
        Some(compass::FOUND) => "found",
        Some(compass::NOT_FOUND) => "notFound",
        _ => return Vec::new(),
    };
    let text = |key: &str| say(known, &format!("string.explorerscompass.{key}"));
    let number = |which| compass::number(stack, which);
    let structure = names::structure(known, &settings::client(), &stack.get(&STRUCTURE_ID).unwrap_or_default());
    let mut lines = vec![[text("status"), text(state)], [text("structure"), structure]];
    if state != "found" {
        lines.push([text("radius"), number(&SEARCH_RADIUS).to_string()]);
    } else if stack.get(&DISPLAY_COORDS).unwrap_or(false) {
        let (x, z) = (number(&FOUND_X), number(&FOUND_Z));
        lines.push([text("coordinates"), format!("{x}, {z}")]);
        lines.push([text("distance"), distance(at, x, z).to_string()]);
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
    fn it_tells_what_the_compass_knows() {
        let _alone = settings::tests::alone();
        let lines = |stack: &ItemStack| lines(&names::tests::English, stack, [3, 70, 4]).concat();
        let mut stack = crate::tests::compass();
        assert!(lines(&stack).is_empty());
        let mut set = |which, value| stack.set(which, value).unwrap();
        set(&compass::COMPASS_STATE, compass::FOUND);
        set(&FOUND_X, 0);
        set(&FOUND_Z, 0);
        stack.set(&STRUCTURE_ID, "minecraft:village_plains".into()).unwrap();
        assert_eq!(lines(&stack), ["Status", "Found", "string.explorerscompass.structure", "Village Plains!"]);
        stack.set(&DISPLAY_COORDS, true).unwrap();
        assert_eq!(lines(&stack)[5..], ["0, 0", "string.explorerscompass.distance", "5"]);
        stack.set(&compass::COMPASS_STATE, compass::NOT_FOUND).unwrap();
        stack.set(&SEARCH_RADIUS, 1600).unwrap();
        assert_eq!(lines(&stack)[4..], ["string.explorerscompass.radius", "1600"]);
    }

    #[test]
    fn distance_is_cut_off() {
        assert_eq!(distance([0, 90, 0], 3, 4), 5);
        assert_eq!(distance([0, 0, 0], 100, 1), 100);
        assert_eq!(distance([-5, 0, -5], -5, -4), 1);
        assert_eq!(distance([30_000_000, 0, 0], -30_000_000, 0), 60_000_000);
    }
}
