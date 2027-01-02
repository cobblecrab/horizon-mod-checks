//! Draws in the guide's own size, `ScaledGuiGraphics` and `SimpleRenderContext`: the guide can be drawn bigger or smaller
//! than the rest of the game's interface.
use super::frame::{Cuts, Piece};
use super::letters::font_name;
use crate::color::Color;
use crate::layout::rect::Rect;
use crate::style::Look;
use mod_api::client::hud_layout::{Blend, GuiTexturedVertex, PoseOp};
use mod_api::{DrawContext, GuiDraw, GuiVertex, Identifier, ItemStack, Text};

pub struct Brush<'a> {
    pub draw: &'a mut dyn DrawContext,
    /// How big one dot of the guide is in dots of the interface.
    scale: f32,
    /// Where everything goes from now on.
    at: [i32; 2],
    before: Vec<[i32; 2]>,
    /// What may be drawn, in dots of the guide on the screen.
    clips: Vec<Rect>,
    /// Drawn together, before anything that isn't a [`GuiDraw`].
    waiting: Vec<GuiDraw>,
}

pub const WHITE: u32 = 0xFFFF_FFFF;

/// No picture has this name: it asks for [`Brush::mark`].
const MARKED: &str = "guideme:marked";

/// What the names of pictures from a writer's folder begin with.
pub const WRITTEN: &str = "guidepage/";

impl<'a> Brush<'a> {
    /// `size` is the screen in dots of the guide.
    pub fn new(draw: &'a mut dyn DrawContext, scale: f32, size: [i32; 2]) -> Brush<'a> {
        Brush {
            draw,
            scale,
            at: [0; 2],
            before: Vec::new(),
            clips: vec![Rect::new(0, 0, size[0], size[1])],
            waiting: Vec::new(),
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Everything until [`Brush::back`] goes this much further.
    pub fn shift(&mut self, x: i32, y: i32) {
        self.before.push(self.at);
        self.at = [self.at[0] + x, self.at[1] + y];
    }

    pub fn back(&mut self) {
        if let Some(at) = self.before.pop() {
            self.at = at;
        }
    }

    /// Where a place is on the screen, in dots of the interface.
    pub fn on_screen(&self, rect: Rect) -> [f32; 4] {
        rect.moved(self.at[0], self.at[1])
            .f32()
            .map(|side| side * self.scale)
    }

    /// `viewport`: what can be seen, from where things go now.
    pub fn viewport(&self) -> Rect {
        let clip = self.clips.last().copied().unwrap_or_default();
        clip.moved(-self.at[0], -self.at[1])
    }

    pub fn clip(&mut self, rect: Rect) {
        self.flush();
        // More than the game allows at once can't happen: only the page, the list and a scene cut something off.
        let _ = self.draw.push_clip(self.on_screen(rect));
        self.clips.push(rect.moved(self.at[0], self.at[1]));
    }

    pub fn unclip(&mut self) {
        self.flush();
        let _ = self.draw.pop_clip();
        self.clips.pop();
    }

    /// Draws what waits.
    pub fn flush(&mut self) {
        if self.waiting.is_empty() {
            return;
        }
        let mut all = std::mem::take(&mut self.waiting);
        if self.scale != 1.0 {
            all.insert(
                0,
                GuiDraw::Push(vec![PoseOp::Scale(self.scale, self.scale)]),
            );
            all.push(GuiDraw::Pop);
        }
        if let Err(why) = self.draw.gui_paint(&all) {
            say!("[guideme] can't draw this text: {why:?}");
        }
    }

    pub fn fill(&mut self, rect: Rect, argb: u32) {
        let rect = rect.moved(self.at[0], self.at[1]);
        if argb >> 24 != 0 && !rect.is_empty() {
            self.waiting.push(GuiDraw::Fill {
                x0: rect.x,
                y0: rect.y,
                x1: rect.right(),
                y1: rect.bottom(),
                color: argb,
            });
        }
    }

    pub fn fill_color(&mut self, rect: Rect, color: Color) {
        self.fill(rect, color.argb());
    }

    /// The colours at the top left, top right, bottom right and bottom left.
    pub fn fill_corners(&mut self, rect: Rect, colors: [u32; 4]) {
        let [x, y, w, h] = rect.f32();
        let places = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        let corner = |index: usize| (places[index], colors[index]);
        self.triangle([corner(0), corner(1), corner(2)]);
        self.triangle([corner(2), corner(3), corner(0)]);
    }

    pub fn triangle(&mut self, corners: [([f32; 2], u32); 3]) {
        let [x, y] = self.at.map(|side| side as f32);
        let corners = corners.map(|(pos, argb)| GuiVertex {
            pos: [pos[0] + x, pos[1] + y],
            argb,
        });
        if let Some(GuiDraw::Triangles(all)) = self.waiting.last_mut() {
            all.push(corners);
        } else {
            self.waiting.push(GuiDraw::Triangles(vec![corners]));
        }
    }

    /// `renderText`.
    pub fn text(&mut self, text: &str, look: &Look, [x, y]: [f32; 2]) {
        let mut own = Text::literal(text);
        own.style.bold = Some(look.bold);
        own.style.italic = Some(look.italic);
        own.style.underlined = Some(look.underlined);
        own.style.strikethrough = Some(look.strikethrough);
        own.style.font = Some(font_name(look.font).to_owned());
        let color = look.color.argb();
        if look.scale == 1.0 {
            self.line(own, [x as i32, y as i32], color, false);
        } else {
            let at = self.at.map(|side| side as f32);
            self.waiting.push(GuiDraw::Push(vec![
                PoseOp::Translate(at[0] + x, at[1] + y),
                PoseOp::Scale(look.scale, look.scale),
            ]));
            self.waiting.push(GuiDraw::Text {
                text: own,
                x: 0,
                y: 0,
                color,
                shadow: false,
            });
            self.waiting.push(GuiDraw::Pop);
        }
    }

    pub fn line(&mut self, text: Text, [x, y]: [i32; 2], color: u32, shadow: bool) {
        self.waiting.push(GuiDraw::Text {
            text,
            x: x + self.at[0],
            y: y + self.at[1],
            color,
            shadow,
        });
    }

    /// `fillIcon` with a picture of the interface that is stretched.
    pub fn sprite(&mut self, sprite: &'static str, rect: Rect, argb: u32) {
        let rect = rect.moved(self.at[0], self.at[1]);
        self.waiting.push(GuiDraw::Sprite {
            sprite: sprite.into(),
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            region: None,
            color: argb,
            blend: Blend::Textured,
        });
    }

    /// A picture in pieces, each with its own part of it.
    pub fn pieces(&mut self, sprite: &str, pieces: &[Piece]) {
        self.flush();
        let [left, top] = self.at.map(|side| side as f32);
        for ([x, y, w, h], [u, v, u_end, v_end]) in pieces {
            let (x, y) = (x + left, y + top);
            let corners = [[x, y], [x, y + h], [x + w, y + h], [x + w, y]];
            let corners = corners.map(|corner| corner.map(|side| side * self.scale));
            let uv = [[*u, *v], [*u, *v_end], [*u_end, *v_end], [*u_end, *v]];
            self.draw.sprite_quad(sprite, corners, uv, None);
        }
    }

    /// A picture that is repeated or cut as its file says, all at once: on a big screen these are thousands of pieces.
    pub fn repeated(&mut self, sprite: &str, rect: Rect, cuts: &Cuts, argb: u32) {
        self.flush();
        let [wide, high] = cuts.dots();
        let rect = rect.moved(self.at[0], self.at[1]);
        let pieces = cuts.pieces(rect);
        let mut all = Vec::with_capacity(pieces.len() * 2);
        for ([x, y, w, h], [u, v, u_end, v_end]) in pieces {
            let corner = |x: f32, y: f32, u: f32, v: f32| {
                let place = [x * self.scale, y * self.scale];
                GuiTexturedVertex::new(place, [u * wide, v * high], argb)
            };
            let corners = [
                corner(x, y, u, v),
                corner(x, y + h, u, v_end),
                corner(x + w, y + h, u_end, v_end),
                corner(x + w, y, u_end, v),
            ];
            all.push([corners[0], corners[1], corners[2]]);
            all.push([corners[0], corners[2], corners[3]]);
        }
        self.draw.sprite_triangles(sprite, &all);
    }

    /// `textHighlight`: all below it in the opposite colour, and all the blue there is. The mixin `marked` does it, because a
    /// mod can't ask for the second half.
    pub fn mark(&mut self, rect: Rect) {
        if rect.is_empty() {
            return;
        }
        self.pieces(MARKED, &[(rect.f32(), [0.0, 0.0, 1.0, 1.0])]);
    }

    /// Fills a place in a way that depends on what is there already.
    pub fn blend(&mut self, rect: Rect, argb: u32, blend: Blend) {
        let rect = rect.moved(self.at[0], self.at[1]);
        if rect.is_empty() {
            return;
        }
        self.waiting.push(GuiDraw::Sprite {
            sprite: "guideme:white".into(),
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            region: None,
            color: argb,
            blend,
        });
    }

    /// [`Brush::blend`] for a place that doesn't fall on whole dots.
    pub fn blend_exactly(&mut self, [x, y, w, h]: [f32; 4], argb: u32, blend: Blend) {
        // A picture stands on whole dots, so it gets smaller ones.
        const PARTS: f32 = 64.0;
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let [left, top] = self.at.map(|side| side as f32);
        self.waiting.push(GuiDraw::Push(vec![
            PoseOp::Translate(left + x, top + y),
            PoseOp::Scale(1.0 / PARTS, 1.0 / PARTS),
        ]));
        self.waiting.push(GuiDraw::Sprite {
            sprite: "guideme:white".into(),
            x: 0,
            y: 0,
            w: (w * PARTS).round() as i32,
            h: (h * PARTS).round() as i32,
            region: None,
            color: argb,
            blend,
        });
        self.waiting.push(GuiDraw::Pop);
    }

    /// A part of a picture file, `from` in dots of the picture, which is `whole` big.
    pub fn picture(&mut self, id: Identifier, rect: Rect, from: Rect, whole: [i32; 2], argb: u32) {
        let rect = rect.moved(self.at[0], self.at[1]);
        if rect.is_empty() {
            return;
        }
        if id.namespace() == "guideme" && id.path().starts_with(WRITTEN) {
            // From a writer's folder: no file of the game, so only the drawing of sprites knows it.
            let part = |place: i32, side: usize| place as f32 / whole[side] as f32;
            let uv = [
                part(from.x, 0),
                part(from.y, 1),
                part(from.x + from.w, 0),
                part(from.y + from.h, 1),
            ];
            let rect = rect.moved(-self.at[0], -self.at[1]);
            return self.pieces(&id.to_string(), &[(rect.f32(), uv)]);
        }
        self.waiting.push(GuiDraw::Texture {
            id,
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            uv: [from.x as f32, from.y as f32],
            src: [from.w, from.h],
            tex: whole,
            color: argb,
        });
    }

    /// `GuiGraphicsExtractor.item`: only its picture.
    pub fn item_alone(&mut self, stack: &ItemStack, [x, y]: [i32; 2]) {
        self.flush();
        let place = [x + self.at[0], y + self.at[1]].map(|side| side as f32 * self.scale);
        self.draw.item_stack(stack, place, 16.0 * self.scale);
    }

    /// `renderItem`: with its number, how worn it is and so on.
    pub fn item(&mut self, stack: &ItemStack, [x, y]: [i32; 2], size: f32) {
        self.flush();
        let place = [x + self.at[0], y + self.at[1]].map(|side| side as f32);
        self.draw.item_stack(
            stack,
            place.map(|side| side * self.scale),
            size * self.scale,
        );
        if stack.count() != 1 {
            let text = stack.count().to_string();
            let wide = self.draw.text_width(&text).ceil() as i32;
            self.waiting.push(GuiDraw::Push(vec![
                PoseOp::Translate(place[0], place[1]),
                PoseOp::Scale(size / 16.0, size / 16.0),
            ]));
            self.waiting.push(GuiDraw::Text {
                text: Text::literal(text),
                x: 17 - wide,
                y: 9,
                color: WHITE,
                shadow: true,
            });
            self.waiting.push(GuiDraw::Pop);
        }
    }

    /// `PanelBlitter` for one panel: its edges are stretched, not repeated.
    pub fn panel(&mut self, rect: Rect) {
        const EDGE: f32 = 4.0;
        const PICTURE: f32 = 16.0;
        self.flush();
        let [x, y, w, h] = rect.moved(self.at[0], self.at[1]).f32();
        let cuts = |from: f32, size: f32| [from, from + EDGE, from + size - EDGE, from + size];
        let (columns, rows) = (cuts(x, w), cuts(y, h));
        let own = cuts(0.0, PICTURE);
        for row in 0..3 {
            for column in 0..3 {
                let part = [
                    columns[column],
                    rows[row],
                    columns[column + 1] - columns[column],
                    rows[row + 1] - rows[row],
                ];
                let from = [
                    own[column],
                    own[row],
                    own[column + 1] - own[column],
                    own[row + 1] - own[row],
                ];
                let part = part.map(|side| side * self.scale);
                self.draw.sprite("guideme:window", from, part, None);
            }
        }
    }
}

impl Drop for Brush<'_> {
    fn drop(&mut self) {
        self.flush();
    }
}
