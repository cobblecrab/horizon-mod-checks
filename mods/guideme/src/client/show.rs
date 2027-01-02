//! Draws the open guide: `GuideScreen.scaledExtractRenderState` and that of `GuideSearchScreen`.
use super::brush::{Brush, WHITE};
use super::nav::Nav;
use super::paint::{self, Around, Icon};
use super::screen::{Here, Open, Part, View};
use super::tooltip;
use crate::color::{Color, Name};
use crate::layout::rect::Rect;
use crate::layout::tree::{Block, Document, Kind, Owner};
use crate::layout::{Context, Metrics};
use crate::spoken::{self, Said, Spoken, What};
use crate::style::{self, Align, BASE, BODY, Look, Style};
use mod_api::client::hud_layout::Blend;
use mod_api::{DrawContext, Text};

/// What is told about the frame that is drawn.
pub struct Frame<'a> {
    pub around: Around<'a>,
    pub here: Here<'a>,
    /// The mouse in dots of the interface.
    pub mouse: [f32; 2],
    /// See [`Nav::update`].
    pub untouched: &'a mut bool,
    /// Since when the box to type in is chosen.
    pub focused_at: u64,
}

impl Open {
    /// The mouse always looks the same here: the original asks for another look in a way that never reaches the game.
    pub fn draw(&mut self, draw: &mut dyn DrawContext, frame: Frame<'_>) {
        let Frame {
            around,
            here,
            mouse: pointer,
            untouched,
            focused_at,
        } = frame;
        self.lay_out(here.metrics);
        self.moved(pointer, here.metrics);
        let mouse = self.whole(pointer);
        let on_page = self.on_page(self.inside(pointer));
        let screen = self.size;
        if let View::Page(shown) = &mut self.view {
            let page = shown.page.id.clone();
            let now = around.now as f64 / 1000.0;
            shown
                .nav
                .update(here.metrics, now, mouse, Some(&page), untouched);
        }
        let mut brush = Brush::new(draw, self.factor as f32, screen);
        let brush = &mut brush;
        let around = &Around {
            mouse: on_page,
            ..around
        };
        brush.repeated(
            "guideme:background",
            self.screen,
            around.behind,
            Name::GuideScreenBackground.argb(),
        );
        let page = self.page;
        match &self.view {
            View::Page(shown) => {
                brush.fill(page, 0x4033_3333);
                self.document(brush, around);
                paint::block(&self.document, shown.title, brush, around);
                let line = Rect::new(self.screen.x, page.y - 1, self.screen.w, 1);
                brush.fill(line, Name::Header1Separator.argb());
                if let Some(source) = &shown.source {
                    let words = say(around, "guideme.guidebook.ContentFrom");
                    footer(brush, around, &words, source, page);
                }
            }
            View::Search(field) => {
                let at = [self.screen.x, 2];
                Icon::Search.paint(brush, at, true, false);
                brush.fill(page, 0x8033_3333);
                if field.text().is_empty() {
                    let words = say(around, "guideme.guidebook.SearchNoQuery");
                    in_the_middle(brush, here.metrics, &words, page);
                } else if self.document.root.is_empty() {
                    let words = say(around, "guideme.guidebook.SearchNoResults");
                    in_the_middle(brush, here.metrics, &words, page);
                } else {
                    self.document(brush, around);
                }
                let line = Rect::new(page.x, page.y - 1, self.screen.w, 1);
                brush.fill(line, Name::Header1Separator.argb());
            }
        }
        // The buttons and the rest.
        let mut told: Option<(Part, Text)> = None;
        for part in self.parts().iter().copied() {
            let over = self.over(part, mouse.map(f64::from));
            let active = self.active(part);
            match (part, &self.view) {
                (Part::Bar, _) => self.bar.paint(brush),
                (Part::Nav, View::Page(shown)) => Nav::paint(&shown.nav, brush, around, mouse),
                (Part::Field, View::Search(field)) => {
                    let focused =
                        (self.focus == Some(part)).then(|| around.now.saturating_sub(focused_at));
                    let mut hint = Text::translate("guideme.guidebook.Search", Vec::new());
                    hint.style.color = Some("dark_gray".to_owned());
                    hint.style.italic = Some(true);
                    field.paint(brush, here.metrics, focused, hint);
                }
                _ => {
                    let Some(icon) = self.icon(part, here.settings.full_width) else {
                        continue;
                    };
                    let rect = self.rect(part);
                    icon.paint(brush, [rect.x, rect.y], active, over);
                    let keyboard = here.keyboard && self.focus == Some(part);
                    if told.is_none() && (over || keyboard) {
                        told = Some((part, Text::translate(icon.key(), Vec::new())));
                    }
                }
            }
        }
        let on_page = self.tooltip(pointer, around.now);
        // Beside a 3D scene. The original has the words, but never shows them (B109).
        if let Some((label, rect)) = self.scene_button() {
            tooltip::button(&label, around, brush, rect, Some(mouse), screen);
        }
        if let Some((part, label)) = &told {
            let over = self.over(*part, mouse.map(f64::from)).then_some(mouse);
            tooltip::button(label, around, brush, self.rect(*part), over, screen);
        }
        if let Some((tip, icon)) = on_page {
            tooltip::paint(&tip, icon, brush, around, mouse, screen);
        }
        brush.flush();
        let places = self
            .parts()
            .iter()
            .map(|part| brush.on_screen(self.rect(*part)));
        let places: Vec<[f32; 4]> = places.collect();
        spoken::say(|| {
            let parts = self.parts().iter().zip(places).enumerate();
            let usable = parts.filter(|(_, (part, _))| self.active(**part));
            let said = usable.map(|(order, (part, rect))| {
                let (name, what) = match (self.icon(*part, here.settings.full_width), self.words())
                {
                    (Some(icon), _) => (say(around, icon.key()), What::Button),
                    (None, Some(words)) if *part == Part::Field => {
                        let name = say(around, "guideme.guidebook.Search");
                        (name, What::Box(words.to_owned()))
                    }
                    _ => (String::new(), What::Quiet),
                };
                Said {
                    what,
                    name,
                    rect,
                    order: order as i32,
                    hovered: self.over(*part, mouse.map(f64::from)),
                    focused: self.focus == Some(*part),
                }
            });
            Spoken {
                title: if self.is_search() {
                    "GuideME Guidebook Search"
                } else {
                    "GuideME Guidebook"
                },
                parts: said.collect(),
            }
        });
    }

    /// `renderDocument`.
    fn document(&self, brush: &mut Brush<'_>, around: &Around<'_>) {
        brush.clip(self.page);
        brush.shift(self.page.x, self.page.y - self.bar.at);
        paint::document(&self.document, brush, around);
        brush.back();
        brush.unclip();
        if around.debug {
            brush.shift(self.page.x, self.page.y - self.bar.at);
            outline(&self.document, brush, around);
            brush.back();
        }
    }
}

fn say(around: &Around<'_>, key: &str) -> String {
    around.host.translate(key).unwrap_or_else(|| key.to_owned())
}

/// `renderFooter`: where the page comes from.
fn footer(brush: &mut Brush<'_>, around: &Around<'_>, words: &str, source: &str, page: Rect) {
    let mut own = Document::default();
    let id = own.block(Block {
        style: Style {
            align: Some(Align::Right),
            ..style::PLAIN
        },
        ..Block::text()
    });
    own.text(Owner::Block(id), format!("{words} "));
    let italic = Style {
        italic: Some(true),
        ..style::PLAIN
    };
    let span = own.span(Owner::Block(id), italic);
    own.text(Owner::Piece(span), source);
    let mut context = Context::new(around.metrics);
    own.lay_out(&mut context, id, [page.x, page.bottom()], page.w);
    paint::block(&own, id, brush, around);
}

/// `renderTextCenteredIn`.
fn in_the_middle(brush: &mut Brush<'_>, metrics: &dyn Metrics, words: &str, place: Rect) {
    let look: Look = BODY.over(BASE);
    let wide = |line: &str| super::letters::width(metrics, line, &look);
    let room = (place.w - 10) as f32;
    let mut lines = vec![String::new()];
    for word in words.split(' ') {
        let last = lines.last_mut().expect("it starts with a line");
        let longer = if last.is_empty() {
            word.to_owned()
        } else {
            format!("{last} {word}")
        };
        if last.is_empty() || wide(&longer) <= room {
            *last = longer;
        } else {
            lines.push(word.to_owned());
        }
    }
    let line_height = metrics.line_height(&look);
    let widest = lines.iter().map(|line| wide(line)).fold(0.0, f32::max) as i32;
    let left = place.x + place.w / 2 - widest / 2;
    let mut y = place.y + place.h / 2 - lines.len() as i32 * line_height / 2;
    for line in lines {
        let x = left as f32 + (widest as f32 - wide(&line)) / 2.0;
        brush.text(&line, &look, [x.trunc(), y as f32]);
        y += line_height;
    }
}

/// How a line of dashes looks, `DashPattern`: how wide, how long a dash and the hole after it, and its colour.
struct Dashes(f32, f32, f32, u32);

/// `renderHoverOutline`: shows what the mouse is on, for who writes a guide.
fn outline(document: &Document, brush: &mut Brush<'_>, around: &Around<'_>) {
    const AROUND: u32 = 0x7FFF_FF00;
    let Some(hit) = document.hovered else { return };
    let (bounds, name) = match hit.block {
        Some(id) => {
            let (block, margin) = (&document[id], document[id].margin);
            let own = block.bounds;
            let sides = [
                (
                    margin.top,
                    Rect::new(own.x, own.y - margin.top, own.w, margin.top),
                ),
                (
                    margin.bottom,
                    Rect::new(own.x, own.bottom(), own.w, margin.bottom),
                ),
                (
                    margin.left,
                    Rect::new(own.x - margin.left, own.y, margin.left, own.h),
                ),
                (
                    margin.right,
                    Rect::new(own.right(), own.y, margin.right, own.h),
                ),
            ];
            for (_, side) in sides.into_iter().filter(|(size, _)| *size > 0) {
                brush.blend(side, AROUND, Blend::Crosshair);
            }
            (own, class_of(&block.kind))
        }
        None => {
            let (width, height) = document.layout.unwrap_or_default();
            let whole = Rect::new(0, 0, width, height);
            (whole, "guideme.document.block.LytDocument")
        }
    };
    let turn = (around.now % 500) as f32 / 500.0;
    dashed(brush, bounds, &Dashes(1.0, 4.0, 3.0, WHITE), turn);
    if let (Some(id), Some(piece)) = (hit.block, hit.piece)
        && let Kind::Text(flow) = &document[id].kind
    {
        for bounds in flow.bounds_of(piece) {
            dashed(brush, bounds, &Dashes(0.5, 2.0, 1.0, 0x7FFF_FFFF), turn);
        }
    }
    let look = Look {
        color: Color::Fixed(WHITE),
        ..BASE
    };
    let wide = super::letters::width(around.metrics, name, &look) as i32;
    brush.fill(Rect::new(bounds.x, bounds.bottom(), wide, 10), 0xFF00_0000);
    brush.text(name, &look, [bounds.x as f32, bounds.bottom() as f32]);
}

/// `DashedRectangle`. The dashes run around.
fn dashed(brush: &mut Brush<'_>, bounds: Rect, line: &Dashes, turn: f32) {
    let Dashes(width, on, off, color) = *line;
    let [x, y, w, h] = bounds.f32();
    let mut side = |from: f32, to: f32, across: f32, down: bool, back: bool| {
        let turn = if back { turn } else { 1.0 - turn };
        let mut at = from - turn * (on + off);
        while at < to {
            let (a, b) = (at.clamp(from, to), (at + on).clamp(from, to));
            let place = if down {
                [across, a, width, b - a]
            } else {
                [a, across, b - a, width]
            };
            brush.blend_exactly(place, color, Blend::Crosshair);
            at += on + off;
        }
    };
    side(x, x + w, y, false, false);
    side(x, x + w, y + h - width, false, true);
    side(y, y + h, x, true, true);
    side(y, y + h, x + w - width, true, false);
}

/// The name of the original's class, which the outline tells.
fn class_of(kind: &Kind) -> &'static str {
    use crate::layout::tree::Shape;
    match kind {
        Kind::Text(flow) if flow.heading.is_some() => "guideme.document.block.LytHeading",
        Kind::Text(_) => "guideme.document.block.LytParagraph",
        Kind::Box(holder) => match &holder.shape {
            Shape::Column => "guideme.document.block.LytVBox",
            Shape::Row { .. } => "guideme.document.block.LytHBox",
            Shape::List { .. } => "guideme.document.block.LytList",
            Shape::ListItem => "guideme.document.block.LytListItem",
            Shape::Cell(_) => "guideme.document.block.table.LytTableCell",
            Shape::ItemGrid => "guideme.document.block.LytItemGrid",
            Shape::SlotGrid { .. } => "guideme.document.block.LytSlotGrid",
            Shape::Scene(_) => "guideme.scene.LytGuidebookScene",
        },
        Kind::Table(_) => "guideme.document.block.table.LytTable",
        Kind::Row(_) => "guideme.document.block.table.LytTableRow",
        Kind::Line => "guideme.document.block.LytThematicBreak",
        Kind::Picture(_) => "guideme.document.block.LytImage",
        Kind::Sprite(..) => "guideme.document.block.LytGuiSprite",
        Kind::Slot(_) => "guideme.document.block.LytSlot",
        Kind::Item(..) => "guideme.document.block.LytItemImage",
        Kind::Viewport => "guideme.scene.LytGuidebookScene$Viewport",
        Kind::Button(_) => "guideme.document.interaction.LytWidget",
        #[cfg(test)]
        Kind::Fixed(_) => "",
    }
}
