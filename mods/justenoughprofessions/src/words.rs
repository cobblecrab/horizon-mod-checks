//! The name of the job above the villager: `ProfessionCategory.renderScrollingString`.
use mod_api::client::hud_layout::PoseOp;
use mod_api::{ClientHost, DrawContext, GuiDraw, Identifier, Text};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The room for the name. A wider one moves from side to side.
const ROOM: i32 = 74;
const LINE: i32 = 9;
/// Wider than this, the name is drawn smaller.
const SMALLER_FROM: i32 = 122;
const SMALLER: f32 = 0.75;
/// `ARGB.opaque(8)`: almost black.
const COLOUR: u32 = 0xFF00_0008;

/// `ProfessionWrapper.getDisplayName`: the key of a job's name in the language files.
pub fn key(job: &Identifier) -> String {
    let name = match job.namespace() {
        "minecraft" => job.path().to_string(),
        other => format!("{other}.{}", job.path()),
    };
    format!("entity.minecraft.villager.{name}")
}

/// How far a name of this width has moved to the left.
fn moved(width: i32, millis: u64) -> i32 {
    let over = f64::from(width - ROOM);
    let turn = millis as f64 / 1000.0;
    let slow = (over * 0.5).max(3.0);
    let at = (FRAC_PI_2 * (TAU * turn / slow).cos()).sin() / 2.0 + 0.5;
    (at * over) as i32
}

/// The name of a job, or its id while Shift is held.
pub fn draw(host: &dyn ClientHost, draw: &mut dyn DrawContext, job: &Identifier) {
    let words = if host.modifiers().shift() { job.to_string() } else { host.text_string(&Text::translate(key(job), vec![])).unwrap_or_default() };
    let words = Text::literal(&words);
    let width = host.text_width(&words).unwrap_or_default();
    let line = |x, y| GuiDraw::Text { text: words.clone(), x, y, color: COLOUR, shadow: false };
    if width <= ROOM {
        let _ = draw.gui_paint(&[line(0, 0)]);
        return;
    }
    let scale = if width > SMALLER_FROM { SMALLER } else { 1.0 };
    let room = [ROOM, LINE].map(|side| (side as f32 * scale).floor());
    let clipped = draw.push_clip([0.0, 0.0, room[0], room[1]]).is_ok();
    let _ = draw.gui_paint(&[GuiDraw::Push(vec![PoseOp::Scale(scale, scale)]), line(-moved(width, host.millis()), 1), GuiDraw::Pop]);
    if clipped {
        let _ = draw.pop_clip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_looked_up_as_minecraft_writes_them() {
        let key = |id| key(&Identifier::parse(id).unwrap());
        assert_eq!(key("minecraft:farmer"), "entity.minecraft.villager.farmer");
        assert_eq!(key("bees:sub/keeper"), "entity.minecraft.villager.bees.sub/keeper");
    }

    #[test]
    fn a_long_name_goes_from_end_to_start_and_back() {
        // 6 too wide: 3 seconds for there and back.
        assert_eq!(moved(80, 0), 6);
        assert_eq!(moved(80, 1500), 0);
        assert_eq!(moved(80, 3000), 6);
        assert_eq!(moved(80, 750), 3);
        // 26 too wide: 13 seconds.
        assert_eq!(moved(100, 6500), 0);
        assert_eq!(moved(100, 13000), 26);
        assert!((0..13000).all(|now| (0..=26).contains(&moved(100, now))));
    }
}
