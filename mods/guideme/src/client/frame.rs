//! The box round a tooltip. The game cuts its pictures in nine parts, and a resource pack may say where.
use crate::layout::rect::Rect;
use mod_api::serde_json::Value;
use mod_api::{ClientHost, Identifier, PackType};

pub const PARTS: [&str; 2] = ["tooltip/background", "tooltip/frame"];

/// What is behind a guide: a small picture, repeated.
pub const BEHIND: &str = "background";

/// `GuiSpriteScaling`: how a picture gets bigger.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cuts {
    size: [i32; 2],
    /// Left, top, right, bottom.
    border: [i32; 4],
    stretched: bool,
    /// How many dots the picture file really has.
    dots: [i32; 2],
}

/// A piece on the screen, and the part of the picture that goes there, from 0 to 1.
pub type Piece = ([f32; 4], [f32; 4]);

impl Cuts {
    /// Those of [`PARTS`].
    pub fn read(host: &dyn ClientHost) -> [Cuts; 2] {
        PARTS.map(|part| Cuts::of(host, "minecraft", part))
    }

    /// That of [`BEHIND`].
    pub fn behind(host: &dyn ClientHost) -> Cuts {
        Cuts::of(host, "guideme", BEHIND)
    }

    fn of(host: &dyn ClientHost, pack: &str, part: &str) -> Cuts {
        let read = |ending: &str| {
            let file = format!("textures/gui/sprites/{part}.png{ending}");
            let file = Identifier::from_parts(pack, &file).ok()?;
            host.resource(PackType::ClientResources, &file)
        };
        let cuts = read(".mcmeta").map(|bytes| Cuts::parse(&bytes));
        Cuts {
            dots: read("")
                .and_then(|picture| dots(&picture))
                .unwrap_or([1; 2]),
            ..cuts.unwrap_or_default()
        }
    }

    pub fn dots(&self) -> [f32; 2] {
        self.dots.map(|side| side as f32)
    }

    fn parse(bytes: &[u8]) -> Cuts {
        let json: Value = mod_api::serde_json::from_slice(bytes).unwrap_or_default();
        let scaling = &json["gui"]["scaling"];
        let number = |value: &Value| value.as_i64().and_then(|number| i32::try_from(number).ok());
        let size = [&scaling["width"], &scaling["height"]].map(|side| number(side).unwrap_or(0));
        let kind = scaling["type"].as_str();
        if !matches!(kind, Some("nine_slice" | "tile")) || size.iter().any(|side| *side <= 0) {
            return Cuts::default();
        }
        let border = &scaling["border"];
        let sides = match number(border) {
            Some(all) => [all; 4],
            None => {
                ["left", "top", "right", "bottom"].map(|side| number(&border[side]).unwrap_or(0))
            }
        };
        Cuts {
            size,
            border: if kind == Some("tile") { [0; 4] } else { sides },
            stretched: scaling["stretch_inner"].as_bool().unwrap_or(false),
            dots: [0; 2],
        }
    }

    /// `blitNineSlicedSprite`.
    pub fn pieces(&self, rect: Rect) -> Vec<Piece> {
        if self.size[0] <= 0 {
            return vec![(rect.f32(), [0.0, 0.0, 1.0, 1.0])];
        }
        let across = self.along(rect.x, rect.w, 0);
        let down = self.along(rect.y, rect.h, 1);
        let mut all = Vec::with_capacity(across.len() * down.len());
        for [y, high, v, v_high] in down {
            for [x, wide, u, u_wide] in &across {
                all.push(([*x, y, *wide, high], [*u, v, *u_wide, v_high]));
            }
        }
        all
    }

    /// The pieces along one side: where, how long, and from where to where in the picture.
    fn along(&self, from: i32, length: i32, side: usize) -> Vec<[f32; 4]> {
        let whole = self.size[side];
        let first = self.border[side].min(length / 2);
        let last = self.border[side + 2].min(length / 2);
        let (inner, own) = (length - first - last, whole - first - last);
        let mut all = Vec::new();
        let mut add = |at: i32, long: i32, picture: i32, picture_long: i32| {
            if long > 0 && picture_long > 0 {
                let share = |dots: i32| dots as f32 / whole as f32;
                all.push([
                    (from + at) as f32,
                    long as f32,
                    share(picture),
                    share(picture + picture_long),
                ]);
            }
        };
        add(0, first, 0, first);
        if self.stretched {
            add(first, inner, first, own);
        } else if own > 0 {
            for at in (0..inner).step_by(own as usize) {
                let long = own.min(inner - at);
                add(first + at, long, first, long);
            }
        }
        add(length - last, last, whole - last, last);
        all
    }
}

/// How wide and high a PNG file is: the first thing it says.
fn dots(picture: &[u8]) -> Option<[i32; 2]> {
    let side = |at: usize| {
        let four = picture.get(at..at + 4)?.try_into().ok()?;
        i32::try_from(u32::from_be_bytes(four)).ok()
    };
    Some([side(16)?, side(20)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_repeats() {
        let own = |ending| {
            let file = format!("assets/guideme/textures/gui/sprites/background.png{ending}");
            std::fs::read(file).expect("our own file")
        };
        let cuts = Cuts::parse(&own(".mcmeta"));
        let pieces = cuts.pieces(Rect::new(0, 0, 40, 16));
        assert_eq!(pieces.len(), 3);
        assert_eq!(pieces[1], ([16.0, 0.0, 16.0, 16.0], [0.0, 0.0, 1.0, 1.0]));
        assert_eq!(pieces[2], ([32.0, 0.0, 8.0, 16.0], [0.0, 0.0, 0.5, 1.0]));
        assert_eq!(dots(&own("")), Some([16, 16]));
    }

    #[test]
    fn a_box_keeps_its_corners() {
        let cuts = Cuts::parse(
            br#"{"gui":{"scaling":{"type":"nine_slice","width":100,"height":100,"border":10,"stretch_inner":true}}}"#,
        );
        let pieces = cuts.pieces(Rect::new(5, 6, 31, 32));
        assert_eq!(pieces.len(), 9);
        assert_eq!(pieces[0], ([5.0, 6.0, 10.0, 10.0], [0.0, 0.0, 0.1, 0.1]));
        assert_eq!(pieces[4], ([15.0, 16.0, 11.0, 12.0], [0.1, 0.1, 0.9, 0.9]));
        assert_eq!(pieces[8], ([26.0, 28.0, 10.0, 10.0], [0.9, 0.9, 1.0, 1.0]));
    }

    #[test]
    fn the_middle_repeats_unless_it_stretches() {
        let cuts = Cuts::parse(
            br#"{"gui":{"scaling":{"type":"nine_slice","width":10,"height":10,"border":{"left":2,"top":0,"right":2,"bottom":0}}}}"#,
        );
        let across = cuts.along(0, 14, 0);
        assert_eq!(across.len(), 4);
        assert_eq!(across[2], [8.0, 4.0, 0.2, 0.6]);
    }

    #[test]
    fn a_picture_without_a_word_about_it_stretches() {
        assert_eq!(Cuts::parse(b"no"), Cuts::default());
        assert_eq!(Cuts::default().pieces(Rect::new(0, 0, 3, 4)).len(), 1);
    }
}
