//! Draws the shared recipes over their empty lines in the chat (`ClientDrawRecipeInChat`).
use crate::game::Game;
use crate::game::host::draw::GameDrawContext;
use ::horizon_client::hud::{Blend, HudBatch};
use ::horizon_client::hud_layout::GuiDraw;
use ::mod_justenoughrecipesharing::{chat, message::Row, room};

/// The chat was just drawn, at `offset` from its usual place.
pub(in crate::game) fn recipes(game: &mut Game<'_>, batch: &mut HudBatch, now: f32, focused: bool, offset: [f32; 2]) {
    let settings = game.chat_options();
    if !chat::may_show(now, focused) || settings.scale <= 0.0 {
        return;
    }
    let rows = rows(game, batch.height as i32, now, focused);
    if rows.is_empty() {
        return;
    }
    let height = if focused { settings.height_focused } else { settings.height_unfocused };
    let look = room::Chat::new(settings.scale, settings.width, height, settings.line_spacing);
    let start = batch.vertices.len();
    {
        let game: &Game<'_> = game;
        chat::draw(game, &mut GameDrawContext::new(game, batch), &look, rows, focused);
    }
    // They were drawn in the chat's own pixels. This is what the chat does to its lines.
    let at = Place { scale: settings.scale, x: offset[0] + 4.0 * settings.scale, y: offset[1] };
    batch.scale_since(start, 0.0, 0.0, at.scale, at.scale);
    batch.translate_since(start, at.x, at.y);
    let pixels = batch.scale;
    for (range, blend) in &mut batch.blends {
        if range.start as usize >= start {
            at.move_cuts(blend, pixels);
        }
    }
    let [x0, y0, x1, y1] = at.of(look.clip(batch.height as i32).map(|side| side as f32));
    batch.clip_since(start, x0, y0, x1, y1);
}

/// The empty lines that show, from the top down, and where their text would be.
fn rows(game: &mut Game<'_>, height: i32, now: f32, focused: bool) -> Vec<(Row, i32)> {
    let row = |draw: GuiDraw| match draw {
        GuiDraw::Text { text, y, .. } => Some((Row::marked(text.spans.first()?.style.insertion.as_deref()?)?, y)),
        _ => None,
    };
    let lines = &mut game.ui.chat;
    // The game leaves out a line that has faded almost away, and a recipe doesn't fade. So this asks how it was a second ago, and looks
    // at the time itself. The sliding of new lines, a setting of Horizon, would change the time too.
    let slides = std::mem::replace(&mut lines.smooth, false);
    let drawn = lines.layout(height, now - 20.0, focused);
    lines.smooth = slides;
    drawn.into_iter().filter_map(row).filter(|(row, _)| focused || room::shows(row.added, now)).collect()
}

/// Where the chat's own pixels are on the screen.
struct Place {
    scale: f32,
    x: f32,
    y: f32,
}

impl Place {
    /// Left, top, right and bottom.
    fn of(&self, [x0, y0, x1, y1]: [f32; 4]) -> [f32; 4] {
        [x0 * self.scale + self.x, y0 * self.scale + self.y, x1 * self.scale + self.x, y1 * self.scale + self.y]
    }
    /// Some things are cut off by the graphics card, at a place that is kept beside them.
    fn move_cuts(&self, blend: &mut Blend, pixels: f32) {
        match blend {
            Blend::GuiFill(_, Some(cut)) | Blend::PackBlitClipped(_, cut) => *cut = self.of(cut.map(f32::from_bits)).map(f32::to_bits),
            // Left, top, width and height in pixels of the window.
            Blend::Depth(cut) | Blend::DepthGlint(cut) | Blend::DepthDynamicTexture(cut, ..) | Blend::DepthScene { clip: cut, .. } => {
                let [x, y, w, h] = cut.map(|side| side as f32);
                let (x, y) = (x * self.scale + self.x * pixels, y * self.scale + self.y * pixels);
                *cut = [x.max(0.0), y.max(0.0), w * self.scale, h * self.scale].map(|side| side as u32);
            }
            _ => {}
        }
    }
}
