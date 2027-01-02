//! A page after it was read: blocks below each other, and text with links and pictures inside them.
//!
//! All blocks and all pieces of text of a page are in two lists, and point at each other with their place in the list.
use super::rect::{Rect, Sides, Size};
use crate::color::{Color, Name, TRANSPARENT};
use crate::layout::flow::Flow;
use crate::scene::view::SceneBox;
use crate::style::{self, BASE, Look, Style};
use mod_api::{ItemStack, Text};
use std::sync::Arc;

/// A block's place in [`Document::blocks`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

/// A piece of text's place in [`Document::pieces`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PieceId(pub u32);

/// `AlignItems`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    Center,
    #[default]
    Start,
    End,
}

/// `BorderStyle`, in the same colour on all sides: nothing in the original gives the sides another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub color: Color,
    pub width: Sides,
}

/// `LytBlock`, and `LytTableRow`, which isn't one in the original but is in the same tree.
#[derive(Debug)]
pub struct Block {
    pub parent: Option<BlockId>,
    pub kind: Kind,
    pub style: Style,
    pub hover: Style,
    pub bounds: Rect,
    pub margin: Sides,
    pub border: Border,
    pub full_width: bool,
    /// Where the page's text says this, for the debug pictures.
    pub source: Option<Source>,
}

/// What the debug pictures say about where a block comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub kind: &'static str,
    pub from: String,
    pub to: String,
}

#[derive(Debug)]
pub enum Kind {
    /// `LytParagraph`, and `LytHeading` when it has a depth.
    Text(Flow),
    /// Everything of the original that is a `LytBox`.
    Box(Box<Holder>),
    /// `LytTable`.
    Table(Table),
    /// `LytTableRow`, with its cells.
    Row(Vec<BlockId>),
    /// `LytThematicBreak`.
    Line,
    /// `LytImage`.
    Picture(Picture),
    /// `LytGuiSprite`: a picture of the interface with its size.
    Sprite(&'static str, Size),
    /// `LytSlot`.
    Slot(Slot),
    /// `LytItemImage`: an item and how big. None is air.
    Item(Option<ItemStack>, f32),
    /// `LytGuidebookScene.Viewport`.
    Viewport,
    /// `LytWidget` with a `GuideIconButton`, only used beside a 3D scene.
    Button(crate::scene::view::Button),
    /// A block of a fixed size, to test with.
    #[cfg(test)]
    Fixed(Size),
}

/// `LytBox` and what its kinds add to it.
#[derive(Debug, Default)]
pub struct Holder {
    pub shape: Shape,
    pub children: Vec<BlockId>,
    pub padding: Sides,
    pub background: Option<Color>,
    pub gap: i32,
    pub place: Place,
    /// `LytStandardRecipeBox` has a panel behind it.
    pub panel: bool,
}

#[derive(Debug, Default)]
pub enum Shape {
    /// `LytVBox`.
    #[default]
    Column,
    /// `LytHBox`.
    Row { wrap: bool },
    /// `LytList`.
    List { ordered: bool, start: i32 },
    /// `LytListItem`.
    ListItem,
    /// `LytTableCell`, with its column.
    Cell(usize),
    /// `LytItemGrid`.
    ItemGrid,
    /// `LytSlotGrid`. The empty places are drawn too.
    SlotGrid {
        width: usize,
        slots: Vec<Option<BlockId>>,
    },
    /// `LytGuidebookScene`.
    Scene(Box<SceneBox>),
}

/// `LytTable`.
#[derive(Debug, Default)]
pub struct Table {
    pub rows: Vec<BlockId>,
    /// Where each column is and how wide.
    pub columns: Vec<(i32, i32)>,
}

/// `LytImage`.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// The picture's file. Without one, or when it can't be read, the picture is the one of a missing texture.
    pub id: Option<Arc<str>>,
    pub size: Size,
    pub title: Option<String>,
}

/// `LytSlot`: the items it shows in turn.
#[derive(Clone, Debug, Default)]
pub struct Slot {
    pub stacks: Vec<ItemStack>,
    pub large: bool,
}

pub const SLOT: i32 = 18;
pub const LARGE_SLOT: i32 = 26;

/// `LytFlowContent`.
#[derive(Debug)]
pub struct Piece {
    pub parent: Option<Owner>,
    pub kind: PieceKind,
    pub style: Style,
    pub hover: Style,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Block(BlockId),
    Piece(PieceId),
}

#[derive(Debug)]
pub enum PieceKind {
    /// `LytFlowText`.
    Text(String),
    /// `LytFlowSpan`, `LytTooltipSpan` and `LytFlowLink`.
    Span {
        children: Vec<PieceId>,
        tooltip: Option<Tooltip>,
        link: Option<Link>,
    },
    /// `LytFlowBreak`.
    Break { clear_left: bool, clear_right: bool },
    /// `LytFlowInlineBlock`.
    Block { block: BlockId, float: Float },
    /// `LytFlowAnchor`, and how far down it is.
    Anchor { name: String, y: i32 },
}

/// `InlineBlockAlignment`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Float {
    #[default]
    No,
    Left,
    Right,
}

/// What a click on a `LytFlowLink` does.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// Nothing, not even a sound: its address was wrong.
    Dead,
    Page(Anchor),
    Outside(String),
    Command {
        command: String,
        close: bool,
    },
}

/// `PageAnchor`: a page, and maybe a place on it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Anchor {
    pub page: Arc<str>,
    pub place: Option<String>,
}

impl Anchor {
    pub fn page(page: impl Into<Arc<str>>) -> Anchor {
        Anchor {
            page: page.into(),
            place: None,
        }
    }
}

/// `GuideTooltip`.
#[derive(Clone, Debug)]
pub enum Tooltip {
    Lines(Vec<Text>),
    /// `ItemTooltip`.
    Item(ItemStack),
    /// `ContentTooltip`: a small page of its own. The number is the block to show.
    Content(Arc<std::sync::Mutex<Document>>, BlockId),
}

/// `LytDocument`.
#[derive(Debug, Default)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub pieces: Vec<Piece>,
    pub root: Vec<BlockId>,
    /// How wide it was laid out, and how high it became.
    pub layout: Option<(i32, i32)>,
    pub hovered: Option<Hit>,
}

/// `HitTestResult`: what the mouse is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// None is the page itself.
    pub block: Option<BlockId>,
    pub piece: Option<PieceId>,
    /// The piece of a text that a picture or something else stands in for. Only links look at it: in the original a picture
    /// in a link can't be clicked (B110).
    pub within: Option<PieceId>,
}

impl Block {
    pub fn new(kind: Kind) -> Block {
        Block {
            parent: None,
            kind,
            style: style::PLAIN,
            hover: style::PLAIN,
            bounds: Rect::default(),
            margin: Sides::default(),
            border: Border {
                color: TRANSPARENT,
                width: Sides::default(),
            },
            full_width: false,
            source: None,
        }
    }

    pub fn holder(shape: Shape) -> Block {
        Block::new(Kind::Box(Box::new(Holder {
            shape,
            ..Holder::default()
        })))
    }

    /// `LytParagraph`.
    pub fn text() -> Block {
        Block::new(Kind::Text(Flow::default()))
    }

    /// `LytHeading`.
    pub fn heading(depth: u8) -> Block {
        Block {
            style: style::heading(depth),
            margin: Sides {
                top: 5,
                bottom: 5,
                ..Sides::default()
            },
            ..Block::new(Kind::Text(Flow {
                heading: Some(depth),
                ..Flow::default()
            }))
        }
    }
}

impl std::ops::Index<BlockId> for Document {
    type Output = Block;
    fn index(&self, id: BlockId) -> &Block {
        &self.blocks[id.0 as usize]
    }
}

impl std::ops::IndexMut<BlockId> for Document {
    fn index_mut(&mut self, id: BlockId) -> &mut Block {
        &mut self.blocks[id.0 as usize]
    }
}

impl std::ops::Index<PieceId> for Document {
    type Output = Piece;
    fn index(&self, id: PieceId) -> &Piece {
        &self.pieces[id.0 as usize]
    }
}

impl std::ops::IndexMut<PieceId> for Document {
    fn index_mut(&mut self, id: PieceId) -> &mut Piece {
        &mut self.pieces[id.0 as usize]
    }
}

impl Document {
    /// A new block that isn't in anything yet.
    pub fn block(&mut self, block: Block) -> BlockId {
        self.blocks.push(block);
        BlockId(self.blocks.len() as u32 - 1)
    }

    /// `append`, to the page itself (`None`) or to a box. A block that was somewhere else leaves there.
    pub fn append(&mut self, to: Option<BlockId>, block: BlockId) {
        self.detach(block);
        self[block].parent = to;
        match to {
            None => {
                self.root.push(block);
                self.layout = None;
            }
            Some(holder) => {
                if let Kind::Box(holder) = &mut self[holder].kind {
                    holder.children.push(block);
                }
            }
        }
    }

    /// `removeChild`, from whatever has it.
    pub fn detach(&mut self, block: BlockId) {
        match self[block].parent.take() {
            Some(holder) => {
                if let Kind::Box(holder) = &mut self[holder].kind {
                    holder.children.retain(|child| *child != block);
                }
            }
            None => {
                let before = self.root.len();
                self.root.retain(|child| *child != block);
                if self.root.len() != before {
                    self.layout = None;
                }
            }
        }
    }

    pub fn holder(&self, id: BlockId) -> Option<&Holder> {
        match &self[id].kind {
            Kind::Box(holder) => Some(holder),
            _ => None,
        }
    }

    pub fn holder_mut(&mut self, id: BlockId) -> Option<&mut Holder> {
        match &mut self[id].kind {
            Kind::Box(holder) => Some(holder),
            _ => None,
        }
    }

    pub fn is_text(&self, id: BlockId) -> bool {
        matches!(self[id].kind, Kind::Text(_))
    }

    /// `getChildren`.
    pub fn children(&self, id: BlockId) -> &[BlockId] {
        match &self[id].kind {
            Kind::Box(holder) => &holder.children,
            Kind::Table(table) => &table.rows,
            Kind::Row(cells) => cells,
            _ => &[],
        }
    }

    /// `LytTable.appendRow`.
    pub fn row(&mut self, table: BlockId) -> BlockId {
        let row = self.block(Block {
            parent: Some(table),
            ..Block::new(Kind::Row(Vec::new()))
        });
        if let Kind::Table(table) = &mut self[table].kind {
            table.rows.push(row);
        }
        row
    }

    /// `LytTableRow.appendCell`.
    pub fn cell(&mut self, row: BlockId) -> BlockId {
        let column = self.children(row).len();
        let mut block = Block {
            parent: Some(row),
            ..Block::holder(Shape::Cell(column))
        };
        if let Kind::Box(holder) = &mut block.kind {
            holder.padding = Sides::all(1);
        }
        let cell = self.block(block);
        if let Some(table) = self[row].parent
            && let Kind::Table(table) = &mut self[table].kind
            && table.columns.len() <= column
        {
            table.columns.push((0, 0));
        }
        if let Kind::Row(cells) = &mut self[row].kind {
            cells.push(cell);
        }
        cell
    }

    /// Something new at the end of a text or of a piece of it.
    pub fn piece(&mut self, owner: Owner, kind: PieceKind) -> PieceId {
        let id = self.loose_piece(kind);
        self.give(owner, id);
        id
    }

    /// A piece that isn't in anything yet, see [`Document::give`].
    pub fn loose_piece(&mut self, kind: PieceKind) -> PieceId {
        self.pieces.push(Piece {
            parent: None,
            kind,
            style: style::PLAIN,
            hover: style::PLAIN,
        });
        PieceId(self.pieces.len() as u32 - 1)
    }

    pub fn give(&mut self, owner: Owner, piece: PieceId) {
        self[piece].parent = Some(owner);
        match owner {
            Owner::Block(block) => {
                if let Kind::Text(flow) = &mut self[block].kind {
                    flow.content.push(piece);
                }
            }
            Owner::Piece(span) => {
                if let PieceKind::Span { children, .. } = &mut self[span].kind {
                    children.push(piece);
                }
            }
        }
    }

    pub fn text(&mut self, owner: Owner, text: impl Into<String>) -> PieceId {
        self.piece(owner, PieceKind::Text(text.into()))
    }

    pub fn span(&mut self, owner: Owner, style: Style) -> PieceId {
        let span = self.piece(
            owner,
            PieceKind::Span {
                children: Vec::new(),
                tooltip: None,
                link: None,
            },
        );
        self[span].style = style;
        span
    }

    /// `LytFlowLink`, not in anything yet: what is wrong with its address comes before it.
    pub fn loose_link(&mut self, tooltip: Option<Tooltip>, link: Link) -> PieceId {
        let piece = self.loose_piece(PieceKind::Span {
            children: Vec::new(),
            tooltip,
            link: Some(link),
        });
        self[piece].style.color = Some(Color::Named(Name::Link));
        self[piece].hover.underlined = Some(true);
        piece
    }

    pub fn line_break(&mut self, owner: Owner) {
        self.piece(
            owner,
            PieceKind::Break {
                clear_left: false,
                clear_right: false,
            },
        );
    }

    /// `resolveStyle` of a block.
    pub fn block_look(&self, id: BlockId) -> Look {
        self[id].style.over(
            self[id]
                .parent
                .map_or(BASE, |parent| self.block_look(parent)),
        )
    }

    fn block_hover_look(&self, id: BlockId, base: Look) -> Look {
        self[id].hover.over(
            self[id]
                .parent
                .map_or(base, |parent| self.block_hover_look(parent, base)),
        )
    }

    /// `resolveStyle` of a piece of text.
    pub fn look(&self, id: PieceId) -> Look {
        self[id].style.over(match self[id].parent {
            Some(Owner::Piece(parent)) => self.look(parent),
            Some(Owner::Block(parent)) => self.block_look(parent),
            None => BASE,
        })
    }

    /// `resolveHoverStyle`: how it looks with the mouse on it, when it normally looks like `base`.
    pub fn hover_look(&self, id: PieceId, base: Look) -> Look {
        self[id].hover.over(match self[id].parent {
            Some(Owner::Piece(parent)) => self.hover_look(parent, base),
            Some(Owner::Block(parent)) => self.block_hover_look(parent, base),
            None => base,
        })
    }

    /// `setHoveredElement`: what the mouse is on now.
    pub fn set_hovered(&mut self, hit: Option<Hit>) {
        if hit == self.hovered {
            return;
        }
        if let Some(block) = self.hovered.and_then(|hit| hit.block) {
            match &mut self[block].kind {
                Kind::Text(flow) => flow.hovered = None,
                Kind::Viewport => {
                    if let Some(whole) = self[block].parent
                        && let Some(scene) = self.scene_mut(whole)
                    {
                        scene.leave();
                    }
                }
                _ => {}
            }
        }
        self.hovered = hit;
        if let Some(Hit {
            block: Some(block),
            piece,
            ..
        }) = hit
            && let Kind::Text(flow) = &mut self[block].kind
        {
            flow.hovered = piece;
        }
    }

    /// `AnchorIndexer.get` and what is done with it: how far down a place on the page is.
    pub fn place_of(&self, name: &str) -> Option<i32> {
        let mut found = None;
        let mut around = None;
        for block in &self.root {
            self.visit(*block, &mut |document, seen| {
                if found.is_some() {
                    return;
                }
                match seen {
                    Seen::Block(id) => {
                        around = Some(id);
                        let heading = matches!(&document[id].kind, Kind::Text(flow) if flow.heading.is_some());
                        if heading && anchor_of(&document.text_of(id)) == name {
                            found = Some(document[id].bounds.y);
                        }
                    }
                    Seen::Piece(id) => {
                        if let PieceKind::Anchor { name: own, y } = &document[id].kind
                            && own == name
                        {
                            let block = around.map_or(0, |id| document[id].bounds.y);
                            found = Some(if *y >= 0 { *y } else { block });
                        }
                    }
                }
            });
        }
        found
    }

    /// `isInclusiveAncestor`.
    pub fn is_in(&self, piece: PieceId, ancestor: PieceId) -> bool {
        let mut at = Some(piece);
        while let Some(id) = at {
            if id == ancestor {
                return true;
            }
            at = match self[id].parent {
                Some(Owner::Piece(parent)) => Some(parent),
                _ => None,
            };
        }
        false
    }

    /// `getTextContent` of a block.
    pub fn text_of(&self, id: BlockId) -> String {
        let mut out = String::new();
        self.visit(id, &mut |document, seen| {
            if let Seen::Piece(piece) = seen
                && let PieceKind::Text(text) = &document[piece].kind
            {
                out.push_str(text);
            }
        });
        out
    }

    /// `LytNode.visit`: everything in a block, in the order of the page. What a 3D scene says about itself isn't in it.
    pub fn visit(&self, id: BlockId, seen: &mut dyn FnMut(&Document, Seen)) {
        seen(self, Seen::Block(id));
        for child in self.children(id) {
            self.visit(*child, seen);
        }
        if let Kind::Text(flow) = &self[id].kind {
            for piece in &flow.content {
                self.visit_piece(*piece, seen);
            }
        }
    }

    fn visit_piece(&self, id: PieceId, seen: &mut dyn FnMut(&Document, Seen)) {
        seen(self, Seen::Piece(id));
        match &self[id].kind {
            PieceKind::Span { children, .. } => children
                .iter()
                .for_each(|child| self.visit_piece(*child, seen)),
            PieceKind::Block { block, .. } => self.visit(*block, seen),
            _ => {}
        }
    }

    /// `pick`: what is at this place of the page.
    pub fn pick(&self, x: i32, y: i32) -> Option<Hit> {
        let (width, height) = self.layout?;
        if !Rect::new(0, 0, width, height).contains(x, y) {
            return None;
        }
        let found = self
            .root
            .iter()
            .find_map(|block| self.pick_block(*block, x, y));
        found.map_or(
            Some(Hit {
                block: None,
                piece: None,
                within: None,
            }),
            |block| self.pick_in(block, x, y),
        )
    }

    /// The same for a block that stands in a text: it isn't anybody's child.
    fn pick_in(&self, block: BlockId, x: i32, y: i32) -> Option<Hit> {
        let Kind::Text(flow) = &self[block].kind else {
            return Some(Hit {
                block: Some(block),
                piece: None,
                within: None,
            });
        };
        let piece = flow.pick(x, y);
        if let Some(piece) = piece
            && let PieceKind::Block { block: inside, .. } = self[piece].kind
        {
            return self
                .pick_block(inside, x, y)
                .and_then(|found| self.pick_in(found, x, y))
                .map(|hit| Hit {
                    within: hit.within.or(Some(piece)),
                    ..hit
                });
        }
        Some(Hit {
            block: Some(block),
            piece,
            within: None,
        })
    }

    /// `pickNode`.
    fn pick_block(&self, id: BlockId, x: i32, y: i32) -> Option<BlockId> {
        if let Kind::Text(flow) = &self[id].kind
            && flow.pick_float(x, y).is_some()
        {
            return Some(id);
        }
        if !self[id].bounds.contains(x, y) {
            return None;
        }
        self.children(id)
            .iter()
            .find_map(|child| self.pick_block(*child, x, y))
            .or(Some(id))
    }
}

/// `normalizeAnchor`: how a heading is written in a link.
fn anchor_of(heading: &str) -> String {
    let small = heading.to_lowercase();
    // Java's `trim` and `\\s`.
    let words = small
        .trim_matches(|sign| sign <= ' ')
        .split([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']);
    let mut out = String::new();
    for (index, word) in words.filter(|word| !word.is_empty()).enumerate() {
        if index > 0 {
            out.push('-');
        }
        out.push_str(word);
    }
    out
}

/// What [`Document::visit`] comes across.
#[derive(Clone, Copy, Debug)]
pub enum Seen {
    Block(BlockId),
    Piece(PieceId),
}
