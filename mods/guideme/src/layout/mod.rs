//! Where everything of a page goes, `Layouts` and what each block does for itself.
mod breaks;
mod breaks_table;
pub mod flow;
pub mod rect;
pub mod tree;

use crate::style::Look;
use rect::{Rect, Sides, round};
use tree::{BlockId, Document, Kind, LARGE_SLOT, Place, SLOT, Shape};

/// `FontMetrics`: how wide signs are.
pub trait Metrics {
    /// Without the size of the text counted in.
    fn advance(&self, code: u32, look: &Look) -> f32;
    fn line_height(&self, look: &Look) -> i32;
}

/// `LayoutContext`: what stands at the side of the page so far.
pub struct Context<'a> {
    pub metrics: &'a dyn Metrics,
    pub left: Vec<Rect>,
    pub right: Vec<Rect>,
}

impl<'a> Context<'a> {
    pub fn new(metrics: &'a dyn Metrics) -> Context<'a> {
        Context {
            metrics,
            left: Vec::new(),
            right: Vec::new(),
        }
    }

    /// `clearFloats`: forgets one side or both, and tells how far down it went.
    fn clear(&mut self, left: bool, right: bool) -> Option<i32> {
        let left = if left {
            std::mem::take(&mut self.left)
        } else {
            Vec::new()
        };
        let right = if right {
            std::mem::take(&mut self.right)
        } else {
            Vec::new()
        };
        left.iter().chain(&right).map(|float| float.bottom()).max()
    }

    fn forget_above(&mut self, y: i32) {
        self.left.retain(|float| float.bottom() > y);
        self.right.retain(|float| float.bottom() > y);
    }

    fn next_bottom(&self, y: i32) -> Option<i32> {
        self.left
            .iter()
            .chain(&self.right)
            .map(|float| float.bottom())
            .filter(|bottom| *bottom > y)
            .min()
    }
}

/// How a group of blocks is laid out, without the space around it: that is always the holder's own.
struct Group {
    full_width: bool,
    padding: Sides,
    gap: i32,
    place: Place,
}

impl Document {
    /// `updateLayout`: the whole page. Does nothing when it already is that wide.
    pub fn update(&mut self, metrics: &dyn Metrics, width: i32) {
        if self.layout.is_some_and(|(before, _)| before == width) {
            return;
        }
        let root = std::mem::take(&mut self.root);
        let group = Group {
            full_width: false,
            padding: Sides::all(5),
            gap: 0,
            place: Place::Start,
        };
        let bounds = self.vertical(&mut Context::new(metrics), &root, [0, 0], width, &group);
        self.root = root;
        self.layout = Some((width, bounds.h));
    }

    /// `LytBlock.layout`.
    pub fn lay_out(
        &mut self,
        context: &mut Context<'_>,
        id: BlockId,
        at: [i32; 2],
        width: i32,
    ) -> Rect {
        let mut bounds = self.compute(context, id, at, width);
        let block = &mut self[id];
        if block.full_width && bounds.w < width {
            bounds.w = width;
        }
        block.bounds = bounds;
        bounds
    }

    fn compute(
        &mut self,
        context: &mut Context<'_>,
        id: BlockId,
        [x, y]: [i32; 2],
        width: i32,
    ) -> Rect {
        match &self[id].kind {
            Kind::Text(_) => flow::lay_out(self, context, id, [x, y], width),
            Kind::Box(_) => self.compute_box(context, id, [x, y], width),
            Kind::Table(_) => self.compute_table(context, id, [x, y], width),
            Kind::Row(_) | Kind::Viewport => self[id].bounds,
            Kind::Line => Rect::new(x, y, width, 6),
            Kind::Picture(picture) => {
                let (mut w, mut h) = (picture.size.w / 4, picture.size.h / 4);
                if w > width {
                    let smaller = width as f32 / w as f32;
                    w = (w as f32 * smaller) as i32;
                    h = (h as f32 * smaller) as i32;
                }
                Rect::new(x, y, w, h)
            }
            Kind::Sprite(_, size) => {
                let (mut w, mut h) = (size.w as f32, size.h as f32);
                if w > width as f32 {
                    let smaller = width as f32 / w;
                    w *= smaller;
                    h *= smaller;
                }
                Rect::new(x, y, round(w), round(h))
            }
            Kind::Slot(slot) => {
                let size = if slot.large { LARGE_SLOT } else { SLOT };
                Rect::new(x, y, size, size)
            }
            Kind::Item(_, scale) => {
                let size = (16.0 * scale).ceil() as i32;
                Rect::new(x, y, size, size)
            }
            Kind::Button(_) => Rect::new(x, y, 16, 16),
            #[cfg(test)]
            Kind::Fixed(size) => Rect::new(x, y, size.w, size.h),
        }
    }

    fn compute_box(
        &mut self,
        context: &mut Context<'_>,
        id: BlockId,
        at: [i32; 2],
        width: i32,
    ) -> Rect {
        let block = &mut self[id];
        let (border, full_width) = (block.border.width, block.full_width);
        let Kind::Box(holder) = &mut block.kind else {
            return Rect::default();
        };
        let around = holder.padding.plus(border);
        let [x, y] = [at[0] + around.left, at[1] + around.top];
        let width = width - around.wide();
        let group = Group {
            full_width,
            padding: Sides::default(),
            gap: holder.gap,
            place: holder.place,
        };
        let children = std::mem::take(&mut holder.children);
        let inner = match &holder.shape {
            Shape::Column | Shape::List { .. } | Shape::Cell(_) => {
                self.vertical(context, &children, [x, y], width, &group)
            }
            Shape::ListItem => {
                let inner =
                    self.vertical(context, &children, [x + LEVEL, y], width - LEVEL, &group);
                inner.expand(Sides {
                    left: LEVEL,
                    ..Sides::default()
                })
            }
            &Shape::Row { wrap } => {
                self.horizontal(context, &children, [x, y], width, &group, wrap)
            }
            Shape::ItemGrid => {
                let columns = (width / SLOT).max(1);
                for (index, slot) in children.iter().enumerate() {
                    let index = index as i32;
                    self.lay_out(
                        context,
                        *slot,
                        [x + index % columns * SLOT, y + index / columns * SLOT],
                        width,
                    );
                }
                let rows = (children.len() as i32 + columns - 1) / columns;
                Rect::new(x, y, columns * SLOT, rows * SLOT)
            }
            Shape::SlotGrid {
                width: columns,
                slots,
            } => {
                let (columns, rows) = (
                    *columns as i32,
                    slots.len().checked_div(*columns).unwrap_or(0) as i32,
                );
                for (index, slot) in slots.clone().into_iter().enumerate() {
                    let index = index as i32;
                    if let Some(slot) = slot {
                        self.lay_out(
                            context,
                            slot,
                            [x + index % columns * SLOT, y + index / columns * SLOT],
                            width,
                        );
                    }
                }
                Rect::new(x, y, SLOT * columns, SLOT * rows)
            }
            Shape::Scene(_) => self.compute_scene(context, id, [x, y], width),
        };
        if let Some(holder) = self.holder_mut(id) {
            holder.children = children;
        }
        inner.expand(around)
    }

    /// `Layouts.verticalLayout`.
    fn vertical(
        &mut self,
        context: &mut Context<'_>,
        children: &[BlockId],
        [x, y]: [i32; 2],
        mut width: i32,
        group: &Group,
    ) -> Rect {
        let padding = group.padding;
        let (mut content_width, mut content_height) = (0, 0);
        for _ in 0..2 {
            let mut inner_y = y + padding.top;
            let inner_width = width - padding.wide();
            (content_width, content_height) = (padding.left, padding.top);
            let mut before = 0;
            for child in children {
                let margin = self[*child].margin;
                inner_y += after_margin(before, margin.top);
                let child_width = (inner_width - margin.wide()).max(1);
                let bounds = self.lay_out(
                    context,
                    *child,
                    [x + padding.left + margin.left, inner_y],
                    child_width,
                );
                inner_y += bounds.h + margin.bottom + group.gap;
                content_width = content_width.max(bounds.right() - x);
                content_height = content_height.max(bounds.bottom() - y);
                before = margin.bottom;
            }
            if content_width <= width {
                break;
            }
            width = content_width;
        }
        if group.full_width {
            content_width = content_width.max(width);
        }
        for child in children {
            let (bounds, margin) = (self[*child].bounds, self[*child].margin);
            if let Some(to) = placed(
                group.place,
                x + padding.left,
                x + content_width,
                bounds.w + margin.wide(),
            ) {
                self.move_to(*child, [to, bounds.y]);
            }
        }
        Rect::new(
            x,
            y,
            content_width + padding.right,
            content_height + padding.bottom,
        )
    }

    /// `Layouts.horizontalLayout`.
    fn horizontal(
        &mut self,
        context: &mut Context<'_>,
        children: &[BlockId],
        [x, y]: [i32; 2],
        width: i32,
        group: &Group,
        wrap: bool,
    ) -> Rect {
        let padding = group.padding;
        let (mut inner_x, mut inner_y) = (x + padding.left, y + padding.top);
        let inner_width = width - padding.wide();
        let (mut content_width, mut content_height) = (padding.left, padding.top);
        let mut widest = content_width;
        let mut before = 0;
        let mut on_line = 0;
        let mut index = 0;
        while let Some(&child) = children.get(index) {
            let margin = self[child].margin;
            inner_x += after_margin(before, margin.left);
            let child_width = (inner_width - content_width - margin.wide()).max(1);
            let bounds = self.lay_out(context, child, [inner_x, inner_y + margin.top], child_width);
            if wrap && bounds.right() + margin.right > x + inner_width && on_line > 0 {
                // Once more, on the next line.
                inner_x = x + padding.left;
                inner_y = y + content_height + group.gap;
                before = 0;
                on_line = 0;
                content_width = padding.left;
                continue;
            }
            inner_x += bounds.w + margin.right + group.gap;
            content_width = content_width.max(bounds.right() - x);
            widest = widest.max(content_width);
            content_height = content_height.max(bounds.bottom() - y);
            before = margin.right;
            on_line += 1;
            index += 1;
        }
        if group.full_width {
            widest = widest.max(width);
        }
        for child in children {
            let (bounds, margin) = (self[*child].bounds, self[*child].margin);
            if let Some(to) = placed(
                group.place,
                y + padding.top,
                y + content_height,
                bounds.h + margin.high(),
            ) {
                self.move_to(*child, [bounds.x, to]);
            }
        }
        Rect::new(
            x,
            y,
            widest + padding.right,
            content_height + padding.bottom,
        )
    }

    /// `LytTable.computeLayout`.
    fn compute_table(
        &mut self,
        context: &mut Context<'_>,
        id: BlockId,
        [x, y]: [i32; 2],
        width: i32,
    ) -> Rect {
        let Kind::Table(table) = &mut self[id].kind else {
            return Rect::default();
        };
        let count = table.columns.len() as i32;
        if count == 0 {
            return Rect::default();
        }
        let cell_width = (width - (count + 1)) / count;
        let mut column_x = x + 1;
        for column in &mut table.columns {
            *column = (column_x, cell_width);
            column_x += cell_width + 1;
        }
        if let Some(last) = table.columns.last_mut() {
            last.1 = x + width - last.0 - 1;
        }
        let (columns, rows) = (table.columns.clone(), table.rows.clone());
        let mut top = y + 1;
        for row in rows {
            let mut bottom = top;
            for (cell, (cell_x, cell_width)) in
                self.children(row).to_vec().into_iter().zip(&columns)
            {
                bottom = bottom.max(
                    self.lay_out(context, cell, [*cell_x, top], *cell_width)
                        .bottom(),
                );
            }
            self[row].bounds = Rect::new(x, top, width, bottom - top);
            top = bottom + 1;
        }
        Rect::new(x, y, width, top - y)
    }

    /// `setLayoutPos`.
    pub fn move_to(&mut self, id: BlockId, [x, y]: [i32; 2]) {
        let block = &mut self[id];
        let (by_x, by_y) = (x - block.bounds.x, y - block.bounds.y);
        if by_x == 0 && by_y == 0 {
            return;
        }
        (block.bounds.x, block.bounds.y) = (x, y);
        let moved = match &mut block.kind {
            Kind::Text(flow) => flow.moved(by_x, by_y),
            Kind::Box(holder) => holder.children.clone(),
            Kind::Table(table) => {
                table.columns.iter_mut().for_each(|column| column.0 += by_x);
                let rows = table.rows.clone();
                rows.into_iter()
                    .flat_map(|row| {
                        self[row].bounds = self[row].bounds.moved(by_x, by_y);
                        self.children(row).to_vec()
                    })
                    .collect()
            }
            _ => return,
        };
        for block in moved {
            let bounds = self[block].bounds;
            self.move_to(block, [bounds.x + by_x, bounds.y + by_y]);
        }
    }
}

/// How far a list item stands to the right.
const LEVEL: i32 = 10;

/// `offsetIntoContentArea`: of two margins next to each other only the biggest counts.
fn after_margin(before: i32, margin: i32) -> i32 {
    if before > 0 {
        before.max(margin) - before
    } else {
        margin
    }
}

/// `alignChildren`: where something of this size goes, or nothing when it stays.
fn placed(place: Place, start: i32, end: i32, size: i32) -> Option<i32> {
    match place {
        Place::Start => None,
        Place::Center => Some(start + (end - start - size) / 2),
        Place::End => Some(end - size),
    }
}

#[cfg(test)]
pub mod tests {
    use super::rect::Size;
    use super::tree::Block;
    use super::*;

    /// Every sign is this wide, and every line 10 high.
    pub struct Fixed(pub f32);

    impl Metrics for Fixed {
        fn advance(&self, _: u32, _: &Look) -> f32 {
            self.0
        }
        fn line_height(&self, _: &Look) -> i32 {
            10
        }
    }

    const PADDING: Sides = Sides {
        left: 3,
        top: 5,
        right: 7,
        bottom: 13,
    };

    /// The original's `LayoutsTest`: these boxes in a row or a column with prime numbers around them.
    fn check(column: bool, sizes: &[[i32; 2]], outer: [i32; 4], inner: &[[i32; 4]]) {
        let mut document = Document::default();
        let boxes: Vec<BlockId> = sizes
            .iter()
            .map(|&[w, h]| document.block(Block::new(Kind::Fixed(Size { w, h }))))
            .collect();
        let group = Group {
            full_width: false,
            padding: PADDING,
            gap: 10,
            place: Place::Start,
        };
        let metrics = Fixed(10.0);
        let mut context = Context::new(&metrics);
        let bounds = if column {
            document.vertical(&mut context, &boxes, [37, 91], 100, &group)
        } else {
            document.horizontal(&mut context, &boxes, [37, 91], 100, &group, true)
        };
        let rect = |[x, y, w, h]: [i32; 4]| Rect::new(x, y, w, h);
        assert_eq!(bounds, rect(outer));
        for (index, inside) in inner.iter().enumerate() {
            assert_eq!(document[boxes[index]].bounds, rect(*inside), "box {index}");
        }
    }

    #[test]
    fn a_row_as_in_the_original() {
        let sizes = [[30, 20], [40, 15], [20, 10]];
        check(false, &[], [37, 91, 10, 18], &[]);
        check(false, &sizes[..1], [37, 91, 40, 38], &[[40, 96, 30, 20]]);
        check(
            false,
            &sizes[..2],
            [37, 91, 90, 38],
            &[[40, 96, 30, 20], [80, 96, 40, 15]],
        );
        check(
            false,
            &sizes,
            [37, 91, 90, 58],
            &[[40, 96, 30, 20], [80, 96, 40, 15], [40, 126, 20, 10]],
        );
    }

    #[test]
    fn a_column_as_in_the_original() {
        let sizes = [[30, 20], [40, 15], [20, 10]];
        check(true, &[], [37, 91, 10, 18], &[]);
        check(true, &sizes[..1], [37, 91, 40, 38], &[[40, 96, 30, 20]]);
        check(
            true,
            &sizes[..2],
            [37, 91, 50, 63],
            &[[40, 96, 30, 20], [40, 126, 40, 15]],
        );
        check(
            true,
            &sizes,
            [37, 91, 50, 83],
            &[[40, 96, 30, 20], [40, 126, 40, 15], [40, 151, 20, 10]],
        );
    }
}
