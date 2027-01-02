//! Draws a page: every block draws itself and what is in it, as in the original.
use super::brush::{Brush, WHITE};
use super::frame::Cuts;
use super::letters::width;
use super::stage::Shapes;
use crate::color::{Color, Name};
use crate::layout::Metrics;
use crate::layout::flow::{Element, What};
use crate::layout::rect::{Rect, Size};
use crate::layout::tree::{Block, BlockId, Document, Kind, SLOT, Shape, Slot};
use crate::scene::view::Button;
use crate::style::{BASE, BODY};
use mod_api::{ClientHost, Identifier, ItemStack};
use std::cell::RefCell;

/// What drawing needs to know beside the page.
pub struct Around<'a> {
    pub host: &'a dyn ClientHost,
    pub shapes: &'a RefCell<Shapes>,
    pub metrics: &'a dyn Metrics,
    /// Where a picture of the page is among the files of the game.
    pub picture: &'a dyn Fn(&str) -> Option<Identifier>,
    /// For what changes with time, in thousandths of a second.
    pub now: u64,
    /// The mouse on the page.
    pub mouse: Option<[i32; 2]>,
    /// The box round a tooltip.
    pub frame: &'a [Cuts; 2],
    pub behind: &'a Cuts,
    /// `showDebugGuiOverlays`.
    pub debug: bool,
}

/// The pictures of `GuideIconButton`, in one file of 64 by 64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Back,
    Forward,
    Close,
    Search,
    HideMarks,
    ShowMarks,
    ZoomOut,
    ZoomIn,
    Reset,
    FullWidth,
    CloseFullWidth,
}

impl Icon {
    fn place(self) -> [i32; 2] {
        let index = self as i32;
        [index % 4 * 16, index / 4 * 16]
    }

    /// The text of the button.
    pub fn key(self) -> &'static str {
        match self {
            Icon::Back => "guideme.guidebook.HistoryGoBack",
            Icon::Forward => "guideme.guidebook.HistoryGoForward",
            Icon::Close => "guideme.guidebook.Close",
            Icon::Search => "guideme.guidebook.Search",
            Icon::HideMarks => "guideme.guidebook.HideAnnotations",
            Icon::ShowMarks => "guideme.guidebook.ShowAnnotations",
            Icon::ZoomOut => "guideme.guidebook.ZoomOut",
            Icon::ZoomIn => "guideme.guidebook.ZoomIn",
            Icon::Reset => "guideme.guidebook.ResetView",
            Icon::FullWidth => "guideme.guidebook.FullWidthView",
            Icon::CloseFullWidth => "guideme.guidebook.CloseFullWidthView",
        }
    }

    /// `GuideIconButton.extractContents`.
    pub fn paint(self, brush: &mut Brush<'_>, at: [i32; 2], active: bool, hovered: bool) {
        let color = match (active, hovered) {
            (false, _) => Name::IconButtonDisabled,
            (true, true) => Name::IconButtonHover,
            (true, false) => Name::IconButtonNormal,
        };
        let [x, y] = self.place();
        if let Ok(id) = Identifier::parse("guideme:textures/guide/buttons.png") {
            brush.picture(
                id,
                Rect::new(at[0], at[1], 16, 16),
                Rect::new(x, y, 16, 16),
                [64, 64],
                color.argb(),
            );
        }
    }
}

/// The picture for a button beside a scene.
pub fn icon_of(button: Button, marks_hidden: bool) -> Icon {
    match button {
        Button::Marks if marks_hidden => Icon::ShowMarks,
        Button::Marks => Icon::HideMarks,
        Button::ZoomIn => Icon::ZoomIn,
        Button::ZoomOut => Icon::ZoomOut,
        Button::Reset => Icon::Reset,
    }
}

/// `LytSlot.getDisplayedStack`: another one every two seconds.
pub fn shown(slot: &Slot, now: u64) -> Option<&ItemStack> {
    let count = slot.stacks.len() as u64;
    let index = (now / 2000).checked_rem(count)?;
    slot.stacks.get(index as usize)
}

/// `LytDocument.render`.
pub fn document(document: &Document, brush: &mut Brush<'_>, around: &Around<'_>) {
    let viewport = brush.viewport();
    for id in &document.root {
        let seen = document[*id].bounds.intersects(viewport)
            || matches!(&document[*id].kind, Kind::Text(flow) if flow.floats_intersect(viewport));
        if seen {
            block(document, *id, brush, around);
        }
    }
}

/// `LytBlock.render`.
pub fn block(document: &Document, id: BlockId, brush: &mut Brush<'_>, around: &Around<'_>) {
    let own = &document[id];
    let bounds = own.bounds;
    match &own.kind {
        Kind::Text(flow) => {
            let hovered = |element: &Element| {
                flow.hovered
                    .is_some_and(|hovered| document.is_in(element.piece, hovered))
            };
            let one = |element: &Element, brush: &mut Brush<'_>| match &element.what {
                What::Text(text, look, hover) => {
                    let look = if hovered(element) { hover } else { look };
                    let at = [element.bounds.x as f32, element.bounds.y as f32];
                    brush.text(text, look, at);
                }
                What::Block(inside) => block(document, *inside, brush, around),
            };
            if bounds.intersects(brush.viewport()) {
                for element in flow.lines.iter().flat_map(|line| &line.elements) {
                    one(element, brush);
                }
            }
            for element in &flow.floats {
                one(element, brush);
            }
            let separator = match flow.heading {
                Some(1) => Name::Header1Separator,
                Some(2) => Name::Header2Separator,
                _ => return,
            };
            let line = Rect::new(bounds.x, bounds.bottom() - 1, bounds.w, 1);
            brush.fill(line, separator.argb());
        }
        Kind::Box(holder) => {
            if holder.panel {
                brush.panel(bounds);
            }
            match &holder.shape {
                Shape::ListItem => list_sign(document, id, brush, around),
                Shape::SlotGrid { width, slots } => {
                    let columns = (*width).max(1);
                    for (index, slot) in slots.iter().enumerate() {
                        if slot.is_none() {
                            let (row, column) =
                                ((index / columns) as i32, (index % columns) as i32);
                            let place = Rect::new(
                                bounds.x + SLOT * column,
                                bounds.y + SLOT * row,
                                SLOT,
                                SLOT,
                            );
                            brush.sprite("guideme:slot", place, WHITE);
                        }
                    }
                }
                Shape::Scene(_) => {
                    super::stage::scene(document, id, brush, around);
                    return;
                }
                _ => {}
            }
            if let Some(color) = holder.background {
                brush.fill_color(bounds, color);
            }
            for child in &holder.children {
                block(document, *child, brush, around);
            }
            border(own, brush);
        }
        Kind::Table(table) => {
            let line = Name::TableBorder.argb();
            let count = table.columns.len().saturating_sub(1);
            for (x, wide) in &table.columns[..count] {
                brush.fill(Rect::new(x + wide, bounds.y, 1, bounds.h), line);
            }
            let count = table.rows.len().saturating_sub(1);
            for row in &table.rows[..count] {
                let below = document[*row].bounds.bottom();
                brush.fill(Rect::new(bounds.x, below, bounds.w, 1), line);
            }
            for cell in table.rows.iter().flat_map(|row| document.children(*row)) {
                block(document, *cell, brush, around);
            }
        }
        Kind::Row(_) | Kind::Viewport => {}
        Kind::Line => {
            let line = Rect { h: 2, ..bounds }.centered_vertically_in(bounds);
            brush.fill(line, Name::ThematicBreak.argb());
        }
        Kind::Picture(picture) => {
            let file = picture
                .id
                .as_ref()
                .and_then(|id| Some(((around.picture)(id)?, picture.size)));
            // A name nothing has: the game draws the picture of a missing one.
            let missing = || {
                let id = Identifier::parse("guideme:missing").ok()?;
                Some((id, Size { w: 16, h: 16 }))
            };
            if let Some((file, size)) = file.or_else(missing) {
                let whole = Rect::new(0, 0, size.w, size.h);
                brush.picture(file, bounds, whole, [size.w, size.h], WHITE);
            }
        }
        Kind::Sprite(sprite, _) => brush.sprite(sprite, bounds, WHITE),
        Kind::Slot(slot) => {
            let (picture, padding) = if slot.large {
                ("guideme:large_slot", 5)
            } else {
                ("guideme:slot", 1)
            };
            brush.sprite(picture, bounds, WHITE);
            if let Some(stack) = shown(slot, around.now) {
                brush.item(stack, [bounds.x + padding, bounds.y + padding], 16.0);
            }
        }
        Kind::Item(stack, scale) => {
            if let Some(stack) = stack {
                brush.item(stack, [bounds.x, bounds.y], 16.0 * scale);
            }
        }
        Kind::Button(button) => {
            let over = around.mouse.is_some_and(|[x, y]| bounds.contains(x, y));
            let hidden = scene_around(document, id).is_some_and(|scene| {
                document
                    .scene_ref(scene)
                    .is_some_and(|scene| scene.marks_hidden)
            });
            icon_of(*button, hidden).paint(brush, [bounds.x, bounds.y], true, over);
        }
        #[cfg(test)]
        Kind::Fixed(_) => {}
    }
}

/// The scene that a button or a viewport belongs to.
pub fn scene_around(document: &Document, id: BlockId) -> Option<BlockId> {
    let mut at = Some(id);
    while let Some(id) = at {
        if document.scene_ref(id).is_some() {
            return Some(id);
        }
        at = document[id].parent;
    }
    None
}

/// `BorderRenderer`.
fn border(block: &Block, brush: &mut Brush<'_>) {
    let (bounds, border) = (block.bounds, block.border.width);
    let inner = bounds.h - border.top - border.bottom;
    let color = block.border.color;
    let mut side = |on: i32, rect: Rect| {
        if on > 0 {
            brush.fill_color(rect, color);
        }
    };
    side(
        border.top,
        Rect::new(bounds.x, bounds.y, bounds.w, border.top),
    );
    let below = bounds.y + border.top;
    side(border.left, Rect::new(bounds.x, below, border.left, inner));
    let right = bounds.right() - border.right;
    side(border.right, Rect::new(right, below, border.right, inner));
    let bottom = bounds.bottom() - border.bottom;
    side(
        border.bottom,
        Rect::new(bounds.x, bottom, bounds.w, border.bottom),
    );
}

/// The number or the dot before a list item, `LytListItem.render`.
fn list_sign(document: &Document, id: BlockId, brush: &mut Brush<'_>, around: &Around<'_>) {
    let bounds = document[id].bounds;
    let list = document[id].parent.and_then(|list| document.holder(list));
    if let Some(list) = list
        && let Shape::List {
            ordered: true,
            start,
        } = list.shape
    {
        let before = list.children.iter().take_while(|child| **child != id);
        let items = before.filter(|child| {
            document
                .holder(**child)
                .is_some_and(|holder| matches!(holder.shape, Shape::ListItem))
        });
        let label = format!("{}.", start.wrapping_add(items.count() as i32));
        let look = BODY.over(BASE);
        let x = (bounds.x + 10) as f32 - width(around.metrics, &label, &look) - 2.0;
        brush.text(&label, &look, [x, bounds.y as f32]);
    } else {
        let dot = Rect::new(bounds.x + 5, bounds.y + 4, 2, 2);
        brush.fill_color(dot, Color::Named(Name::BodyText));
    }
}
