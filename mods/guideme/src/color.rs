//! Colours: the ones with a name, fixed ones, and lighter or darker versions of both. The original also knows a dark
//! mode, but it never turns that on, so only its light colours are used.

/// `ColorValue`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    Named(Name),
    Fixed(u32),
}

pub const WHITE: Color = Color::Fixed(0xFFFF_FFFF);
pub const TRANSPARENT: Color = Color::Fixed(0);

impl Color {
    pub fn argb(self) -> u32 {
        match self {
            Color::Named(name) => name.argb(),
            Color::Fixed(argb) => argb,
        }
    }

    pub fn tone(self) -> Tone {
        Tone::of(self.argb())
    }
}

macro_rules! names {
    ($($name:ident $text:literal $argb:literal,)*) => {
        /// `SymbolicColor`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Name { $($name,)* }

        impl Name {
            pub fn argb(self) -> u32 {
                match self { $(Name::$name => $argb,)* }
            }

            /// `SymbolicColor.valueOf`, for a name in capitals.
            fn from_capitals(text: &str) -> Option<Name> {
                match text { $($text => Some(Name::$name),)* _ => None }
            }
        }
    };
}

names! {
    Link "LINK" 0xFF00D5FF,
    BodyText "BODY_TEXT" 0xFFD2D2D2,
    ErrorText "ERROR_TEXT" 0xFFFF0000,
    CraftingRecipeType "CRAFTING_RECIPE_TYPE" 0xFF404040,
    ThematicBreak "THEMATIC_BREAK" 0xFF373737,
    Header1Separator "HEADER1_SEPARATOR" 0x7FFFFFFF,
    Header2Separator "HEADER2_SEPARATOR" 0x7FD2D2D2,
    NavbarBgTop "NAVBAR_BG_TOP" 0xFF000000,
    NavbarBgBottom "NAVBAR_BG_BOTTOM" 0x7F000000,
    NavbarRowHover "NAVBAR_ROW_HOVER" 0xFF212121,
    NavbarRowCurrent "NAVBAR_ROW_CURRENT" 0x3000D5FF,
    NavbarExpandArrow "NAVBAR_EXPAND_ARROW" 0xFFEEEEEE,
    TableBorder "TABLE_BORDER" 0xFF7C7C7C,
    IconButtonNormal "ICON_BUTTON_NORMAL" 0xFFC8C8C8,
    IconButtonDisabled "ICON_BUTTON_DISABLED" 0xFF404040,
    IconButtonHover "ICON_BUTTON_HOVER" 0xFF00D5FF,
    InWorldBlockHighlight "IN_WORLD_BLOCK_HIGHLIGHT" 0xCC999999,
    SceneBackground "SCENE_BACKGROUND" 0x14000000,
    GuideScreenBackground "GUIDE_SCREEN_BACKGROUND" 0xE53F3F3F,
    BlockquoteBackground "BLOCKQUOTE_BACKGROUND" 0x40FFFFFF,
    Black "BLACK" 0xFF000000,
    DarkBlue "DARK_BLUE" 0xFF0000AA,
    DarkGreen "DARK_GREEN" 0xFF00AA00,
    DarkAqua "DARK_AQUA" 0xFF00AAAA,
    DarkRed "DARK_RED" 0xFFAA0000,
    DarkPurple "DARK_PURPLE" 0xFFAA00AA,
    Gold "GOLD" 0xFFAAAA00,
    Gray "GRAY" 0xFFAAAAAA,
    DarkGray "DARK_GRAY" 0xFF555555,
    Blue "BLUE" 0xFF5555FF,
    Green "GREEN" 0xFF55FF55,
    Aqua "AQUA" 0xFF55FFFF,
    Red "RED" 0xFFFF5555,
    LightPurple "LIGHT_PURPLE" 0xFFFF55FF,
    Yellow "YELLOW" 0xFFFFFF55,
    White "WHITE" 0xFFFFFFFF,
}

impl Name {
    /// A colour by the name a page gives it, in small letters or capitals.
    pub fn find(text: &str) -> Option<Name> {
        Name::from_capitals(&text.to_uppercase())
    }
}

/// `Colors.hexToRgb`: `#RGB`, `#RGBA`, `#RRGGBB` or `#RRGGBBAA`, also without the `#`. Anything else is 0.
pub fn hex_to_rgb(hex: &str) -> u32 {
    let digits = hex.strip_prefix('#').unwrap_or(hex);
    let Some(digits) = digits
        .chars()
        .map(|sign| sign.to_digit(16))
        .collect::<Option<Vec<u32>>>()
    else {
        return 0;
    };
    let [r, g, b, a] = match *digits {
        [r, g, b] => [r * 17, g * 17, b * 17, 255],
        [r, g, b, a] => [r * 17, g * 17, b * 17, a * 17],
        [r, s, g, h, b, c] => [r * 16 + s, g * 16 + h, b * 16 + c, 255],
        [r, s, g, h, b, c, a, z] => [r * 16 + s, g * 16 + h, b * 16 + c, a * 16 + z],
        _ => return 0,
    };
    a << 24 | r << 16 | g << 8 | b
}

/// `MutableColor`: a colour taken apart, to make it lighter or darker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    r: f32,
    g: f32,
    b: f32,
    pub a: f32,
}

impl Tone {
    pub fn of(argb: u32) -> Tone {
        let part = |shift: u32| (argb >> shift & 255) as f32 / 255.0;
        Tone {
            r: part(16),
            g: part(8),
            b: part(0),
            a: part(24),
        }
    }

    pub fn argb(self) -> u32 {
        // Java's Math.round: half a step always goes up.
        let byte = |part: f32| (f64::from(part * 255.0) + 0.5).floor().clamp(0.0, 255.0) as u32;
        byte(self.a) << 24 | byte(self.r) << 16 | byte(self.g) << 8 | byte(self.b)
    }

    pub fn faded(self, by: f32) -> Tone {
        Tone {
            a: self.a * by,
            ..self
        }
    }

    pub fn darker(self, percent: f32) -> Tone {
        self.lighter(-percent)
    }

    /// The lightness of the Oklab colour space, `percent` more of it.
    #[allow(clippy::excessive_precision)]
    pub fn lighter(self, percent: f32) -> Tone {
        let Tone { r, g, b, a } = self;
        let root = |cone: f32| f64::from(cone).cbrt() as f32;
        let l = root(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
        let m = root(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
        let s = root(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
        let light = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
        let green_red = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
        let blue_yellow = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
        let light = (light * (100.0 + percent) / 100.0).clamp(0.0, 1.0);
        let l = light + 0.3963377774 * green_red + 0.2158037573 * blue_yellow;
        let m = light - 0.1055613458 * green_red - 0.0638541728 * blue_yellow;
        let s = light - 0.0894841775 * green_red - 1.2914855480 * blue_yellow;
        let (l, m, s) = (l * l * l, m * m * m, s * s * s);
        Tone {
            r: (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s).clamp(0.0, 1.0),
            g: (-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s).clamp(0.0, 1.0),
            b: (-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s).clamp(0.0, 1.0),
            a,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's `ColorsTest`.
    #[test]
    fn colours_of_hexadecimal_numbers() {
        for (text, r, g, b, a) in [
            ("#FF0000", 255, 0, 0, 255),
            ("FF0000", 255, 0, 0, 255),
            ("#00FF00", 0, 255, 0, 255),
            ("#0000FF", 0, 0, 255, 255),
            ("#000000", 0, 0, 0, 255),
            ("#FFFFFF", 255, 255, 255, 255),
            ("#F00", 255, 0, 0, 255),
            ("#0F0", 0, 255, 0, 255),
            ("#00F", 0, 0, 255, 255),
            ("#FF000080", 255, 0, 0, 128),
            ("#00FF0040", 0, 255, 0, 64),
            ("#0000FF00", 0, 0, 255, 0),
            ("#F008", 255, 0, 0, 136),
            ("#0F04", 0, 255, 0, 68),
            ("#00F0", 0, 0, 255, 0),
            ("abc", 170, 187, 204, 255),
            ("#abc", 170, 187, 204, 255),
            ("#AbC123", 171, 193, 35, 255),
            ("#AbC12380", 171, 193, 35, 128),
        ] {
            assert_eq!(
                hex_to_rgb(text),
                (a << 24) | (r << 16) | (g << 8) | b,
                "{text}"
            );
        }
        for text in [
            "",
            "#FF",
            "#FFFFFFF",
            "#FFFFFFFFF",
            "#FFG000",
            "FFG000",
            "#FF-000",
            "##FF0000",
            "#FF00000G",
        ] {
            assert_eq!(hex_to_rgb(text), 0, "{text}");
        }
        assert_eq!(hex_to_rgb("#FF000088"), hex_to_rgb("#F008"));
    }

    #[test]
    fn colours_by_name() {
        assert_eq!(Name::find("dark_blue"), Some(Name::DarkBlue));
        assert_eq!(Name::find("Link"), Some(Name::Link));
        assert_eq!(Name::find("pink"), None);
    }
}
