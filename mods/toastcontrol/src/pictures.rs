//! The see-through backgrounds. The original's are Minecraft's own with less colour, so ours are made from the player's own game.

/// Where the originals' are, by name.
pub fn path(name: &str) -> String {
    format!("assets/toastcontrol/textures/gui/sprites/toast/{name}.png")
}

/// Minecraft's picture behind each kind, and ours.
pub const NAMES: [&str; 4] = ["advancement", "recipe", "system", "tutorial"];

pub fn vanilla(name: &str) -> String {
    format!("assets/minecraft/textures/gui/sprites/toast/{name}.png")
}

/// Half see-through, 32 high. Minecraft's own for system messages is 64 high: the original leaves out the plain part below its light.
/// Gives the height and the pixels.
pub fn translucent(width: usize, height: usize, rgba: &[u8]) -> (usize, Vec<u8>) {
    let row = width * 4;
    let mut pixels = match height {
        64 => [&rgba[..29 * row], &rgba[61 * row..]].concat(),
        _ => rgba.to_vec(),
    };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[3] = pixel[3].min(127);
    }
    (pixels.len() / row, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_high_picture_loses_its_plain_part_and_everything_half_its_colour() {
        let high: Vec<u8> = (0..64)
            .flat_map(|row| [row, 1, 2, if row == 5 { 0 } else { 255 }])
            .collect();
        let (height, pixels) = translucent(1, 64, &high);
        let rows: Vec<u8> = pixels.chunks(4).map(|p| p[0]).collect();
        assert_eq!((height, rows), (32, (0..29).chain(61..64).collect()));
        assert!(
            pixels
                .chunks(4)
                .enumerate()
                .all(|(row, p)| p[3] == if row == 5 { 0 } else { 127 })
        );
        assert_eq!(translucent(1, 32, &high[..128]).0, 32);
    }
}
