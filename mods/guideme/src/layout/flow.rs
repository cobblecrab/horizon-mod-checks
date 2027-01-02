//! Text put on lines, `FlowBuilder` and `LineBuilder`: links and pictures stand between the words, and pictures can also
//! stand at the side with the text beside them.
use super::Context;
use super::breaks::last_before_end;
use super::rect::{Rect, Sides, Size, round};
use super::tree::{BlockId, Document, Float, Kind, PieceId, PieceKind};
use crate::style::{Align, BASE, Look, White};

/// The text of a `LytParagraph` or `LytHeading`.
#[derive(Debug, Default)]
pub struct Flow {
    pub heading: Option<u8>,
    pub padding: Sides,
    pub content: Vec<PieceId>,
    pub lines: Vec<Line>,
    /// What stands at the side.
    pub floats: Vec<Element>,
    /// What the mouse is on.
    pub hovered: Option<PieceId>,
}

#[derive(Debug, PartialEq)]
pub struct Line {
    pub bounds: Rect,
    pub elements: Vec<Element>,
}

/// `LineElement`.
#[derive(Debug, PartialEq)]
pub struct Element {
    pub bounds: Rect,
    pub piece: PieceId,
    pub what: What,
}

#[derive(Debug, PartialEq)]
pub enum What {
    /// `LineTextRun`: how it looks, and how with the mouse on it.
    Text(String, Look, Look),
    /// `LineBlock`.
    Block(BlockId),
}

impl Flow {
    /// `pick`.
    pub fn pick(&self, x: i32, y: i32) -> Option<PieceId> {
        self.pick_float(x, y).or_else(|| {
            let lines = self.lines.iter().filter(|line| line.bounds.contains(x, y));
            lines
                .flat_map(|line| &line.elements)
                .find(|element| element.bounds.contains(x, y))
                .map(|found| found.piece)
        })
    }

    pub fn pick_float(&self, x: i32, y: i32) -> Option<PieceId> {
        self.floats
            .iter()
            .find(|element| element.bounds.contains(x, y))
            .map(|found| found.piece)
    }

    pub fn floats_intersect(&self, bounds: Rect) -> bool {
        self.floats
            .iter()
            .any(|element| element.bounds.intersects(bounds))
    }

    /// `enumerateContentBounds`: where everything of this piece is.
    pub fn bounds_of(&self, piece: PieceId) -> impl Iterator<Item = Rect> + '_ {
        let elements = self
            .lines
            .iter()
            .flat_map(|line| &line.elements)
            .chain(&self.floats);
        elements
            .filter(move |element| element.piece == piece)
            .map(|element| element.bounds)
    }

    /// Moves the lines, but not what stands at the side: the original forgets those. Gives the blocks that must move too.
    pub fn moved(&mut self, x: i32, y: i32) -> Vec<BlockId> {
        let mut blocks = Vec::new();
        for line in &mut self.lines {
            line.bounds = line.bounds.moved(x, y);
            for element in &mut line.elements {
                element.bounds = element.bounds.moved(x, y);
                if let What::Block(block) = element.what {
                    blocks.push(block);
                }
            }
        }
        blocks
    }
}

/// Java's `Character.isWhitespace`.
pub fn is_white(code: u32) -> bool {
    matches!(code, 0x9..=0xD | 0x1C..=0x20 | 0x1680 | 0x2000..=0x2006 | 0x2008..=0x200A | 0x2028 | 0x2029 | 0x205F | 0x3000)
}

struct Builder<'a, 'm> {
    document: &'a mut Document,
    context: &'a mut Context<'m>,
    align: Align,
    lines: Vec<Line>,
    floats: Vec<Element>,
    open: Vec<Element>,
    left: i32,
    width: i32,
    /// How far down the open line is, how far right the next word goes, and what is left for it.
    y: i32,
    x: i32,
    remaining: i32,
}

/// `FlowBuilder.computeLayout`.
pub fn lay_out(
    document: &mut Document,
    context: &mut Context<'_>,
    id: BlockId,
    at: [i32; 2],
    width: i32,
) -> Rect {
    let align = document.block_look(id).align;
    let Kind::Text(flow) = &mut document[id].kind else {
        return Rect::default();
    };
    let padding = flow.padding;
    let (at, width) = (
        [at[0] + padding.left, at[1] + padding.top],
        width - padding.wide(),
    );
    let content = std::mem::take(&mut flow.content);
    let mut builder = Builder {
        document,
        context,
        align,
        lines: Vec::new(),
        floats: Vec::new(),
        open: Vec::new(),
        left: at[0],
        width,
        y: at[1],
        x: 0,
        remaining: 0,
    };
    builder.remaining = builder.space().max(0);
    for piece in &content {
        builder.add(*piece);
    }
    builder.end_line();
    let bounds = Rect::new(
        at[0],
        at[1],
        builder
            .lines
            .iter()
            .map(|line| line.bounds.w)
            .max()
            .unwrap_or(0),
        builder.y - at[1] + padding.bottom,
    );
    let (lines, floats) = (builder.lines, builder.floats);
    if let Kind::Text(flow) = &mut document[id].kind {
        (flow.content, flow.lines, flow.floats) = (content, lines, floats);
    }
    bounds
}

impl Builder<'_, '_> {
    fn add(&mut self, id: PieceId) {
        match &mut self.document[id].kind {
            PieceKind::Span { children, .. } => {
                let children = std::mem::take(children);
                children.iter().for_each(|child| self.add(*child));
                if let PieceKind::Span {
                    children: empty, ..
                } = &mut self.document[id].kind
                {
                    *empty = children;
                }
            }
            PieceKind::Anchor { y, .. } => *y = self.y,
            &mut PieceKind::Break {
                clear_left,
                clear_right,
            } => {
                if self.open.is_empty() {
                    let nothing = What::Text(String::new(), BASE, BASE);
                    self.open.push(Element {
                        bounds: Rect::default(),
                        piece: id,
                        what: nothing,
                    });
                }
                self.end_line();
                if let Some(bottom) = self.context.clear(clear_left, clear_right) {
                    self.y = self.y.max(bottom);
                }
            }
            &mut PieceKind::Block { block, float } => self.add_block(id, block, float),
            PieceKind::Text(text) => {
                let text = std::mem::take(text);
                self.add_text(id, &text);
                if let PieceKind::Text(empty) = &mut self.document[id].kind {
                    *empty = text;
                }
            }
        }
    }

    /// `appendInlineBlock`.
    fn add_block(&mut self, piece: PieceId, block: BlockId, float: Float) {
        // It is measured on its own first, as if nothing else is on the page.
        let measured = self.document.lay_out(
            &mut Context::new(self.context.metrics),
            block,
            [0, 0],
            self.width,
        );
        let size = Size {
            w: measured.right(),
            h: measured.bottom(),
        };
        let margin = self.document[block].margin;
        let outer = size.w + margin.wide();
        self.make_room(outer);
        let what = What::Block(block);
        let bounds = match float {
            Float::No => Rect::new(self.x + margin.left, margin.top, size.w, size.h),
            Float::Left => Rect::new(
                self.left_edge() + margin.left,
                self.y + margin.top,
                size.w,
                size.h,
            ),
            Float::Right => Rect::new(
                self.right_edge() - size.w + margin.right,
                self.y + margin.top,
                size.w,
                size.h,
            ),
        };
        let element = Element {
            bounds,
            piece,
            what,
        };
        if float == Float::No {
            self.x += size.w;
            self.open.push(element);
            self.remaining -= size.w;
            return;
        }
        self.document
            .lay_out(self.context, block, [bounds.x, bounds.y], size.w);
        if float == Float::Left {
            let taken = Sides {
                right: margin.right,
                bottom: margin.bottom,
                ..Sides::default()
            };
            self.context.left.push(bounds.expand(taken));
        } else {
            let taken = Sides {
                left: margin.left,
                bottom: margin.bottom,
                ..Sides::default()
            };
            self.context.right.push(bounds.expand(taken));
        }
        self.floats.push(element);
        self.remaining -= outer;
    }

    /// `ensureSpaceIsAvailable`: on the next line, or below what stands at the side.
    fn make_room(&mut self, width: i32) {
        if width <= self.remaining {
            return;
        }
        self.end_line();
        if width <= self.remaining {
            return;
        }
        while let Some(bottom) = self.context.next_bottom(self.y) {
            self.y = bottom;
            self.context.forget_above(bottom);
            self.remaining = self.space().max(0);
            if width <= self.remaining {
                break;
            }
        }
    }

    /// `appendText` and `iterateRuns`.
    fn add_text(&mut self, piece: PieceId, text: &str) {
        let look = self.document.look(piece);
        let hover = self.document.hover_look(piece, look);
        let metrics = self.context.metrics;
        let advance = |code: u32| metrics.advance(code, &look) * look.scale;
        let before = match self.open.last().map(|element| &element.what) {
            Some(What::Text(text, ..)) if !text.is_empty() => text.chars().next_back(),
            None => Some('\n'),
            Some(_) => None,
        };
        let mut was_white = before.is_some_and(|sign| is_white(sign.into()));
        let can_break_at_start = was_white;
        let mut wide = 0.0_f32;
        let mut run: Vec<u16> = Vec::new();
        for sign in text.chars() {
            let mut code = u32::from(sign);
            if sign == '\n' {
                if look.white == White::Normal {
                    code = 0x20;
                } else {
                    self.put(piece, &run, wide, look, hover);
                    if self.open.is_empty() {
                        // An empty line, which the original leaves out (B111).
                        self.skip_line(metrics.line_height(&look));
                    }
                    self.end_line();
                    run.clear();
                    // The original forgets this one: each line breaks sooner than the one before (B114).
                    wide = 0.0;
                    was_white = true;
                    self.remaining = self.space().max(0);
                    continue;
                }
            }
            if is_white(code) {
                if was_white && look.white == White::Normal {
                    continue;
                }
                was_white = true;
            } else {
                was_white = false;
            }
            let more = advance(code);
            if wide + more > self.remaining as f32 {
                let at = if was_white {
                    run.len()
                } else {
                    run.push(code as u16);
                    let at = last_before_end(&run);
                    run.pop();
                    at
                };
                if at > 0 || can_break_at_start {
                    // Each half of a sign that takes two is counted for itself, as in Java.
                    let mut wide_before = 0.0;
                    for half in &run[..at] {
                        wide_before += advance(u32::from(*half));
                    }
                    self.put(piece, &run[..at], wide_before, look, hover);
                    self.end_line();
                    wide -= wide_before;
                    run.drain(..at);
                    if let Some(&first) = run.first()
                        && is_white(first.into())
                    {
                        run.remove(0);
                        wide -= advance(first.into());
                    }
                } else {
                    self.put(piece, &run, wide, look, hover);
                    self.end_line();
                    run.clear();
                    wide = 0.0;
                }
                self.remaining = self.space().max(0);
                if was_white {
                    continue;
                }
            }
            wide += more;
            if let Some(sign) = char::from_u32(code) {
                run.extend_from_slice(sign.encode_utf16(&mut [0; 2]));
            }
        }
        self.put(piece, &run, wide, look, hover);
    }

    fn put(&mut self, piece: PieceId, run: &[u16], wide: f32, look: Look, hover: Look) {
        if run.is_empty() {
            return;
        }
        let bounds = Rect::new(
            self.x,
            0,
            round(wide),
            self.context.metrics.line_height(&look),
        );
        self.open.push(Element {
            bounds,
            piece,
            what: What::Text(String::from_utf16_lossy(run), look, hover),
        });
        self.x += bounds.w;
        self.remaining -= bounds.w;
    }

    fn end_line(&mut self) {
        if self.open.is_empty() {
            return;
        }
        self.context.forget_above(self.y);
        let mut elements = std::mem::take(&mut self.open);
        let height = elements
            .iter()
            .map(|element| element.bounds.bottom())
            .fold(1, i32::max);
        let wide = elements
            .iter()
            .map(|element| element.bounds.right())
            .fold(0, i32::max);
        let (start, end) = (self.left_edge(), self.right_edge());
        let by = match self.align {
            Align::Left => start,
            Align::Center => start + ((end - start) - wide) / 2,
            Align::Right => end - wide,
        };
        let mut right = self.left;
        for element in &mut elements {
            element.bounds = element.bounds.moved(by, self.y);
            if let What::Block(block) = element.what {
                let Rect { x, y, w, .. } = element.bounds;
                self.document.lay_out(self.context, block, [x, y], w);
            }
            right = right.max(element.bounds.right());
        }
        let bounds = Rect::new(self.left, self.y, right - self.left, height);
        self.lines.push(Line { bounds, elements });
        self.y += height;
        self.context.forget_above(self.y);
        self.x = 0;
        self.remaining = self.space();
    }

    fn skip_line(&mut self, height: i32) {
        let bounds = Rect::new(self.left, self.y, 0, height);
        self.lines.push(Line {
            bounds,
            elements: Vec::new(),
        });
        self.y += height;
        self.context.forget_above(self.y);
        self.remaining = self.space();
    }

    fn space(&self) -> i32 {
        self.right_edge() - self.left_edge()
    }

    fn left_edge(&self) -> i32 {
        self.context
            .left
            .iter()
            .map(|float| float.right())
            .max()
            .unwrap_or(self.left)
    }

    fn right_edge(&self) -> i32 {
        self.context
            .right
            .iter()
            .map(|float| float.x)
            .min()
            .unwrap_or(self.left + self.width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::tests::Fixed;
    use crate::layout::tree::{Block, Owner};

    /// The lines of these texts after each other, with room for `signs` of 5 dots each.
    fn lines(signs: i32, texts: &[&str]) -> Vec<String> {
        written(signs, texts, White::Normal).0
    }

    /// The same, with how high all lines are together.
    fn written(signs: i32, texts: &[&str], white: White) -> (Vec<String>, i32) {
        let mut document = Document::default();
        let block = document.block(Block::text());
        document[block].style.white = Some(white);
        for text in texts {
            document.text(Owner::Block(block), *text);
        }
        document.lay_out(&mut Context::new(&Fixed(5.0)), block, [0, 0], signs * 5);
        let Kind::Text(flow) = &document[block].kind else {
            unreachable!()
        };
        let text = |element: &Element| match &element.what {
            What::Text(text, ..) => text.clone(),
            What::Block(_) => String::new(),
        };
        let lines = flow.lines.iter();
        let lines = lines.map(|line| line.elements.iter().map(text).collect());
        (lines.collect(), document[block].bounds.h)
    }

    /// Code keeps its empty lines (B111), and every line has the whole width (B114).
    #[test]
    fn lines_of_code_stay_as_they_were_written() {
        let text = "one\n\n\ntwo\nthree\nfour";
        let (found, height) = written(5, &[text], White::Pre);
        assert_eq!(found, ["one", "", "", "two", "three", "four"]);
        let (_, one) = written(5, &["one"], White::Pre);
        assert_eq!(height, 6 * one);
    }

    /// The original's `LineBuilderTest`.
    #[test]
    fn lines_break_as_in_the_original() {
        assert_eq!(lines(3, &["A ", "BC"]), ["A ", "BC"]);
        assert_eq!(lines(3, &["A BC"]), ["A ", "BC"]);
        assert_eq!(lines(1, &["A B"]), ["A", "B"]);
        assert_eq!(lines(3, &["A  B"]), ["A B"]);
        assert_eq!(lines(5, &["A Bを変更す"]), ["A Bを変", "更す"]);
    }
}
