//! How text looks. A piece of text only says what it changes, the rest comes from what it stands in.
use crate::color::{self, Color, Name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Uniform,
    Default,
}

/// `WhiteSpaceMode`. The others the original knows are never used by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum White {
    /// Several spaces are one, and a new line is a space.
    Normal,
    /// Everything stays as it was typed.
    Pre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// `TextStyle`: only what is said.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style {
    pub scale: Option<f32>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underlined: Option<bool>,
    pub strikethrough: Option<bool>,
    pub font: Option<Font>,
    pub color: Option<Color>,
    pub white: Option<White>,
    pub align: Option<Align>,
}

/// `ResolvedTextStyle`: everything is known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub scale: f32,
    pub bold: bool,
    pub italic: bool,
    pub underlined: bool,
    pub strikethrough: bool,
    pub font: Font,
    pub color: Color,
    pub white: White,
    pub align: Align,
}

/// `DefaultStyles.BASE_STYLE`.
pub const BASE: Look = Look {
    scale: 1.0,
    bold: false,
    italic: false,
    underlined: false,
    strikethrough: false,
    font: Font::Uniform,
    color: Color::Named(Name::BodyText),
    white: White::Normal,
    align: Align::Left,
};

/// `TextStyle.EMPTY`.
pub const PLAIN: Style = Style {
    scale: None,
    bold: None,
    italic: None,
    underlined: None,
    strikethrough: None,
    font: None,
    color: None,
    white: None,
    align: None,
};
pub const BODY: Style = Style {
    font: Some(Font::Uniform),
    color: Some(Color::Named(Name::BodyText)),
    ..PLAIN
};
pub const ERROR: Style = Style {
    color: Some(Color::Named(Name::ErrorText)),
    ..PLAIN
};
pub const RECIPE_TYPE: Style = Style {
    font: Some(Font::Uniform),
    color: Some(Color::Named(Name::CraftingRecipeType)),
    ..PLAIN
};
pub const SEARCH_HIGHLIGHT: Style = Style {
    bold: Some(true),
    underlined: Some(true),
    ..PLAIN
};

/// `HEADING1` to `HEADING6`.
pub fn heading(depth: u8) -> Style {
    let sized = |scale, font| Style {
        scale: Some(scale),
        font: Some(font),
        ..PLAIN
    };
    let bold = Some(true);
    match depth {
        1 => Style {
            bold,
            color: Some(color::WHITE),
            ..sized(1.3, Font::Default)
        },
        2 => sized(1.1, Font::Default),
        3 => sized(1.0, Font::Default),
        4 => Style {
            bold,
            ..sized(1.1, Font::Uniform)
        },
        5 => Style {
            bold,
            ..sized(1.0, Font::Uniform)
        },
        6 => sized(1.0, Font::Uniform),
        _ => BODY,
    }
}

impl Style {
    /// `mergeWith`.
    pub fn over(self, base: Look) -> Look {
        Look {
            scale: self.scale.unwrap_or(base.scale),
            bold: self.bold.unwrap_or(base.bold),
            italic: self.italic.unwrap_or(base.italic),
            underlined: self.underlined.unwrap_or(base.underlined),
            strikethrough: self.strikethrough.unwrap_or(base.strikethrough),
            font: self.font.unwrap_or(base.font),
            color: self.color.unwrap_or(base.color),
            white: self.white.unwrap_or(base.white),
            align: self.align.unwrap_or(base.align),
        }
    }
}
