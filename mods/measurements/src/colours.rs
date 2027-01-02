//! The colours of the settings, which are Minecraft's sixteen dyes and three words.

/// `DyeColor`: its name, `getTextureDiffuseColor` and `getTextColor`.
pub const DYES: [(&str, u32, u32); 16] = [
    ("WHITE", 0xF9FFFE, 0xFFFFFF),
    ("ORANGE", 0xF9801D, 0xFF681F),
    ("MAGENTA", 0xC74EBD, 0xFF00FF),
    ("LIGHT_BLUE", 0x3AB3DA, 0x9AC0CD),
    ("YELLOW", 0xFED83D, 0xFFFF00),
    ("LIME", 0x80C71F, 0xBFFF00),
    ("PINK", 0xF38BAA, 0xFF69B4),
    ("GRAY", 0x474F52, 0x808080),
    ("LIGHT_GRAY", 0x9D9D97, 0xD3D3D3),
    ("CYAN", 0x169C9C, 0x00FFFF),
    ("PURPLE", 0x8932B8, 0xA020F0),
    ("BLUE", 0x3C44AA, 0x0000FF),
    ("BROWN", 0x835432, 0x8B4513),
    ("GREEN", 0x5E7C16, 0x00FF00),
    ("RED", 0xB02E26, 0xFF0000),
    ("BLACK", 0x1D1D21, 0x000000),
];
const YELLOW: usize = 4;
const BLUE: usize = 11;
const GREEN: usize = 13;
const RED: usize = 14;

/// `LineColor` and `TextColor`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Colour {
    Random,
    /// Red for x, green for y, blue for z. Only the numbers have it.
    Xyzrgb,
    /// Its place in [`DYES`].
    Dye(usize),
}

impl Colour {
    pub const DEFAULT: Self = Self::Dye(YELLOW);

    /// As NeoForge reads such a word: capitals don't matter.
    pub fn read(word: &str, for_numbers: bool) -> Option<Self> {
        if word.eq_ignore_ascii_case("RANDOM") {
            return Some(Self::Random);
        }
        if for_numbers && word.eq_ignore_ascii_case("XYZRGB") {
            return Some(Self::Xyzrgb);
        }
        DYES.iter().position(|(name, ..)| word.eq_ignore_ascii_case(name)).map(Self::Dye)
    }

    /// The words in the order of the original, which its settings page goes through.
    pub fn words(for_numbers: bool) -> Vec<&'static str> {
        let first: &[&str] = if for_numbers { &["RANDOM", "XYZRGB"] } else { &["RANDOM"] };
        first.iter().copied().chain(DYES.iter().map(|(name, ..)| *name)).collect()
    }

    /// The colour of a new box's lines.
    pub fn of_lines(self, random: impl FnOnce() -> usize) -> u32 {
        let dye = match self {
            Self::Dye(dye) => dye,
            Self::Random => random(),
            Self::Xyzrgb => YELLOW,
        };
        stroke(DYES[dye].1)
    }

    /// The colours of a new box's three numbers. A random one is the same for all three.
    pub fn of_numbers(self, random: impl FnOnce() -> usize) -> [u32; 3] {
        let dyes = match self {
            Self::Dye(dye) => [dye; 3],
            Self::Random => [random(); 3],
            Self::Xyzrgb => [RED, GREEN, BLUE],
        };
        dyes.map(|dye| 0xFF00_0000 | DYES[dye].2)
    }
}

/// `ARGB.colorFromFloat` with what `MeasurementBox.render` gives it. Java goes over fractions there and rounds down.
fn stroke(rgb: u32) -> u32 {
    let channel = |value: f32| (value * 255.0).floor() as u32;
    let part = |shift: u32| channel((rgb >> shift & 255) as f32 / 255.0);
    channel(0.95) << 24 | part(16) << 16 | part(8) << 8 | part(0)
}

/// `ARGB.multiply`, for the corner of a box that shows the directions.
pub fn multiply(a: u32, b: u32) -> u32 {
    [24, 16, 8, 0].iter().fold(0, |colour, shift| colour | ((a >> shift & 255) * (b >> shift & 255) / 255) << shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_read_as_in_java() {
        assert_eq!(Colour::read("yellow", false), Some(Colour::DEFAULT));
        assert_eq!(Colour::read("Light_Blue", true), Some(Colour::Dye(3)));
        assert_eq!(Colour::read("random", false), Some(Colour::Random));
        assert_eq!((Colour::read("XYZRGB", true), Colour::read("XYZRGB", false)), (Some(Colour::Xyzrgb), None));
        assert_eq!(Colour::read("TEAL", true), None);
    }

    #[test]
    fn a_box_gets_its_colours() {
        let never = || unreachable!();
        assert_eq!(Colour::DEFAULT.of_lines(never), 0xF2FE_D83D);
        assert_eq!(Colour::Random.of_lines(|| 15), 0xF21D_1D21);
        assert_eq!(Colour::Xyzrgb.of_numbers(never), [0xFFFF_0000, 0xFF00_FF00, 0xFF00_00FF]);
        assert_eq!(Colour::Random.of_numbers(|| 9), [0xFF00_FFFF; 3]);
    }

    #[test]
    fn colours_are_multiplied_as_in_java() {
        assert_eq!(multiply(0xF2FE_D83D, 0xFFFF_7777), 0xF2FE_641C);
        assert_eq!(multiply(0xF2FE_D83D, 0xFF77_FF77), 0xF276_D81C);
    }
}
