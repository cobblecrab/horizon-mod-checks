//! The station's screen.
use mod_api::{ClientHost, DrawContext, Identifier, Screen};

use crate::words::{fill, seconds, with_suffix};

const PICTURE: &str = "charginggadgets:charging_station";
/// `Color.DARK_GRAY`.
const DARK: u32 = 0xFF40_4040;

pub fn layout() -> Screen {
    Screen {
        width: 176.0,
        height: 166.0,
        slots: vec![Some([65.0, 43.0]), Some([119.0, 43.0])],
        // Without these two Horizon starts the player's own slots in the corner.
        inventory_x: 8.0,
        inventory_y: 84.0,
        own_labels: true,
        own_background: true,
        ..Screen::default()
    }
}

/// What the server said last: the power, the room for it, the ticks left and all ticks of what burns.
fn told(data: &[i32]) -> [i32; 4] {
    let at = |slot: usize| data.get(slot).copied().unwrap_or(0);
    [at(0).wrapping_mul(32), at(1).wrapping_mul(32), at(2), at(3)]
}

/// The parts of the picture that lie over it: where they go, where they come from, and their size.
fn parts(data: &[i32]) -> Vec<([i32; 2], [i32; 2], [i32; 2])> {
    let [power, most, left, all] = told(data);
    let mut parts = Vec::new();
    if all > 0 {
        let high = left.wrapping_mul(13) / all;
        parts.push(([66, 39 - high], [176, 13 - high], [14, high + 1]));
    }
    if most > 0 {
        // More than 30,678,337 is too much for the original's sum. It then shows a wrong bar or none (PORT.md, B33).
        let high = match power.checked_mul(70) {
            Some(sum) => sum / most,
            None => i32::try_from(i64::from(power) * 70 / i64::from(most)).unwrap_or(70).min(70),
        };
        parts.push(([8, 78 - high], [176, 84 - high], [16, high + 1]));
    }
    parts.retain(|(_, _, [_, high])| *high > 0);
    parts
}

pub fn draw(host: &dyn ClientHost, draw: &mut dyn DrawContext, [x, y]: [f32; 2], data: &[i32]) {
    // A resource pack's picture may be larger.
    let picture = Identifier::parse(PICTURE).ok().and_then(|picture| host.gui_sprite(&picture));
    let [wide, high] = picture.map_or([1.0; 2], |picture| picture.size.map(|size| size as f32 / 256.0));
    let whole = ([0, 0], [0, 0], [176, 166]);
    for (to, from, size) in [whole].into_iter().chain(parts(data)) {
        let [to, from, size] = [to, from, size].map(|pair| pair.map(|number| number as f32));
        let from = [from[0] * wide, from[1] * high, size[0] * wide, size[1] * high];
        draw.sprite(PICTURE, from, [x + to[0], y + to[1], size[0], size[1]], None);
    }
    let name = say(host, "block.charginggadgets.charging_station");
    draw.text(&name, [x + 55.0, y + 8.0], DARK, false);
}

fn say(host: &dyn ClientHost, key: &str) -> String {
    host.translate(key).unwrap_or_else(|| key.to_owned())
}

/// The two lines beside the mouse when it's on the bar.
pub fn tooltip(host: &dyn ClientHost, [x, y]: [f32; 2], data: &[i32]) -> Option<[String; 2]> {
    // Java knows only whole pixels.
    if !(8..25).contains(&(x.floor() as i32)) || !(8..80).contains(&(y.floor() as i32)) {
        return None;
    }
    let [power, most, left, _] = told(data);
    let power = fill(&say(host, "screen.charginggadgets.energy"), &[&with_suffix(power), &with_suffix(most)]);
    let fire = match left {
        ..=0 => say(host, "screen.charginggadgets.no_fuel"),
        _ => fill(&say(host, "screen.charginggadgets.burn_time"), &[&seconds(left)]),
    };
    Some([power, fire])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_own_slots_lie_in_their_frames() {
        let screen = layout();
        assert_eq!([screen.inventory_x, screen.inventory_y], [8.0, 84.0]);
    }

    #[test]
    fn the_bars_grow_from_below() {
        assert_eq!(parts(&[]), []);
        assert_eq!(parts(&[0, 31_250, 0, 0]), [([8, 78], [176, 84], [16, 1])]);
        assert_eq!(parts(&[31_250, 31_250, 32, 32]), [
            ([66, 26], [176, 0], [14, 14]),
            ([8, 8], [176, 14], [16, 71]),
        ]);
        assert_eq!(parts(&[15_625, 31_250, 1, 32]), [
            ([66, 39], [176, 13], [14, 1]),
            ([8, 43], [176, 49], [16, 36]),
        ]);
        // A station without room has no bar.
        assert_eq!(parts(&[0, 0, 0, 0]), []);
    }

    /// In Java 32,000,000 * 70 is -2,054,967,296, and 64,000,000 * 70 is 185,032,704, so there these bars are wrong.
    #[test]
    fn a_very_big_station_has_a_right_bar() {
        let full = vec![([8, 8], [176, 14], [16, 71])];
        for most in [958_698, 1_000_000, 2_000_000, i32::MAX / 32] {
            assert_eq!(parts(&[most, most, 0, 0]), full, "{most}");
            assert_eq!(parts(&[most / 2, most, 0, 0]).len(), 1);
            assert!((34..=35).contains(&(parts(&[most / 2, most, 0, 0])[0].2[1] - 1)), "{most}");
        }
        // More in it than fits, after the setting went down.
        assert_eq!(parts(&[i32::MAX / 32, 1, 0, 0]), full);
    }
}
