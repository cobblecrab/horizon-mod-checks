//! `Offset`: a spot on the screen that a player can set, from one of nine points.
use crate::cfg::{Config, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    MiddleCenter,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Anchor {
    pub const PLACES: [(Self, &'static str); 9] = [
        (Self::TopLeft, "top_left"),
        (Self::TopCenter, "top_center"),
        (Self::TopRight, "top_right"),
        (Self::MiddleLeft, "middle_left"),
        (Self::MiddleCenter, "middle_center"),
        (Self::MiddleRight, "middle_right"),
        (Self::BottomLeft, "bottom_left"),
        (Self::BottomCenter, "bottom_center"),
        (Self::BottomRight, "bottom_right"),
    ];

    pub fn name(self) -> &'static str {
        Self::PLACES[self as usize].1
    }

    /// Top left when nobody knows it.
    pub fn parse(name: &str) -> Self {
        Self::PLACES.iter().find(|(_, known)| *known == name).map_or_else(
            || {
                log::error!("Failed to parse invalid Anchor Point {name}");
                Self::TopLeft
            },
            |(anchor, _)| *anchor,
        )
    }

    pub fn x(self, width: i32) -> i32 {
        width * (self as i32 % 3) / 2
    }

    pub fn y(self, height: i32) -> i32 {
        height * (self as i32 / 3) / 2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offset {
    pub anchor: Anchor,
    pub x: i32,
    pub y: i32,
}

impl Offset {
    /// Where the left side of something this big comes.
    pub fn left(&self, window: Size, element: Size) -> i32 {
        self.anchor.x(window.width) - self.anchor.x(element.width) + self.x
    }

    pub fn top(&self, window: Size, element: Size) -> i32 {
        self.anchor.y(window.height) - self.anchor.y(element.height) + self.y
    }

    pub fn load(key: &str, group: &str, usual: Self, config: &mut Config) -> Self {
        let anchor = config.string(&format!("{key} Anchor Point"), group, usual.anchor.name(), "The anchor point for this element.");
        Self {
            anchor: Anchor::parse(&anchor),
            x: config.int(&format!("{key} X Offset"), group, usual.x, -1000, 1000, "The X offset for this element."),
            y: config.int(&format!("{key} Y Offset"), group, usual.y, -1000, 1000, "The Y Offset for this element."),
        }
    }

    /// Changes what [`Self::load`] made in the file.
    pub fn save(&self, key: &str, group: &str, config: &mut Config) {
        config.set(group, &format!("{key} Anchor Point"), self.anchor.name(), Kind::Text);
        config.set(group, &format!("{key} X Offset"), &self.x.to_string(), Kind::Integer);
        config.set(group, &format!("{key} Y Offset"), &self.y.to_string(), Kind::Integer);
        config.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_nine_points() {
        let (window, element) = (Size { width: 427, height: 241 }, Size { width: 11, height: 7 });
        let at = |name| {
            let offset = Offset { anchor: Anchor::parse(name), x: 1, y: -1 };
            (offset.left(window, element), offset.top(window, element))
        };
        assert_eq!(at("top_left"), (1, -1));
        assert_eq!(at("middle_center"), (213 - 5 + 1, 120 - 3 - 1));
        assert_eq!(at("bottom_right"), (427 - 11 + 1, 241 - 7 - 1));
        assert_eq!(at("nonsense"), (1, -1));
        assert!(Anchor::PLACES.iter().all(|(anchor, name)| anchor.name() == *name));
    }
}
