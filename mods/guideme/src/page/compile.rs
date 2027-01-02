//! From a page that was read to what stands on the screen, `PageCompiler`.
use super::attributes::plain_or;
use super::game::{Files, Game};
use super::ids::{self, Target};
use crate::color::{Color, Name};
use crate::guides::{Guide, Page};
use crate::layout::rect::{Sides, Size};
use crate::layout::tree::{
    Block, BlockId, Document, Float, Kind as Shown, Link, Owner, Picture, PieceId, PieceKind,
    Shape, Source, Tooltip,
};
use crate::md::{Align, Kind, Node};
use crate::style::{self, Style, White};
use mod_api::Text;

/// Something the original doesn't reckon with: it stops putting the page together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crash(pub String);

pub type Done<T = ()> = Result<T, Crash>;

/// `LytBlockContainer`: what blocks can be put in.
#[derive(Clone, Copy, Debug)]
pub enum Parent<'n> {
    Page,
    In(BlockId),
    /// In a line of text, where the tag's `float` says how.
    Line(Owner, &'n Node),
}

/// `LytErrorSink`: where to say what is wrong.
#[derive(Clone, Copy, Debug)]
pub enum Sink<'n> {
    Blocks(Parent<'n>),
    Text(Owner),
}

/// Space above and below most blocks.
const SPACING: i32 = 5;

const ERROR: Style = Style {
    color: Some(Color::Named(Name::ErrorText)),
    white: Some(White::Pre),
    ..style::PLAIN
};
const CODE: Style = Style {
    italic: Some(true),
    white: Some(White::Pre),
    ..style::PLAIN
};
const BOLD: Style = Style {
    bold: Some(true),
    ..style::PLAIN
};
pub const ITALIC: Style = Style {
    italic: Some(true),
    ..style::PLAIN
};
const STRUCK: Style = Style {
    strikethrough: Some(true),
    ..style::PLAIN
};

pub struct Compiler<'a> {
    pub guide: &'a Guide,
    pub files: &'a dyn Files,
    pub game: &'a dyn Game,
    /// The name of this page.
    pub page: &'a str,
    text: &'a str,
    pub out: Document,
    /// What goes to the log.
    pub log: Vec<String>,
}

/// `PageCompiler.compile`.
pub fn compile(
    guide: &Guide,
    files: &dyn Files,
    game: &dyn Game,
    page: &Page,
) -> (Done<Document>, Vec<String>) {
    let mut compiler = Compiler {
        guide,
        files,
        game,
        page: &page.id,
        text: &page.text,
        out: Document::default(),
        log: Vec::new(),
    };
    let done = compiler.blocks(&page.tree.children, Parent::Page);
    (done.map(|()| compiler.out), compiler.log)
}

/// Part of a text, counted as Java does.
pub fn part(text: &str, from: usize, to: usize) -> String {
    let units: Vec<u16> = text
        .encode_utf16()
        .skip(from)
        .take(to.saturating_sub(from))
        .collect();
    String::from_utf16_lossy(&units)
}

/// `UnistNode.type`.
fn called(kind: &Kind) -> &'static str {
    match kind {
        Kind::Root => "root",
        Kind::Heading(_) => "heading",
        Kind::Paragraph => "paragraph",
        Kind::Text(_) => "text",
        Kind::Emphasis => "emphasis",
        Kind::Strong => "strong",
        Kind::Delete => "delete",
        Kind::InlineCode(_) => "inlineCode",
        Kind::Code { .. } => "code",
        Kind::Break => "break",
        Kind::ThematicBreak => "thematicBreak",
        Kind::Blockquote => "blockquote",
        Kind::List { .. } => "list",
        Kind::ListItem { .. } => "listItem",
        Kind::Link { .. } => "link",
        Kind::LinkReference { .. } => "linkReference",
        Kind::Image { .. } => "image",
        Kind::ImageReference { .. } => "imageReference",
        Kind::Definition { .. } => "definition",
        Kind::Table(_) => "table",
        Kind::TableRow => "tableRow",
        Kind::TableCell => "tableCell",
        Kind::Yaml(_) => "yamlFrontmatter",
        Kind::Block(_) => "mdxJsxFlowElement",
        Kind::Inline(_) => "mdxJsxTextElement",
    }
}

/// Where in the page's text a node stands.
pub fn source(node: &Node) -> Option<Source> {
    let span = node.span?;
    let place = |point: crate::md::Point| format!("{}:{}", point.line, point.column);
    Some(Source {
        kind: called(&node.kind),
        from: place(span.start),
        to: place(span.end),
    })
}

impl Compiler<'_> {
    /// `append`.
    pub fn append(&mut self, parent: Parent<'_>, block: BlockId) -> Done {
        match parent {
            Parent::Page => self.out.append(None, block),
            Parent::In(holder) => self.out.append(Some(holder), block),
            Parent::Line(owner, tag) => {
                let float = match plain_or(tag, "float", "none")? {
                    "left" => Float::Left,
                    "right" => Float::Right,
                    _ => Float::No,
                };
                self.out.piece(owner, PieceKind::Block { block, float });
            }
        }
        Ok(())
    }

    /// `appendError`.
    pub fn wrong(&mut self, sink: Sink<'_>, text: &str, node: &Node) -> Done {
        match sink {
            Sink::Blocks(parent) => {
                let paragraph = self.error_block(text, node);
                self.append(parent, paragraph)
            }
            Sink::Text(owner) => {
                self.error(owner, text, node);
                Ok(())
            }
        }
    }

    fn error_block(&mut self, text: &str, node: &Node) -> BlockId {
        let paragraph = self.out.block(Block::text());
        self.error(Owner::Block(paragraph), text, node);
        paragraph
    }

    /// `createErrorFlowContent`: what is wrong, the line it is in, and a sign that points at it.
    pub fn error(&mut self, owner: Owner, text: &str, node: &Node) {
        let span = self.out.span(owner, ERROR);
        let owner = Owner::Piece(span);
        let Some(at) = node.span.map(|span| span.start) else {
            self.log.push(text.to_owned());
            return;
        };
        let units: Vec<u16> = self.text.encode_utf16().collect();
        let is_end = |unit: &u16| *unit == u16::from(b'\n');
        let until = units.len().min(at.offset + 1);
        let start = units[..until]
            .iter()
            .rposition(is_end)
            .map_or(0, |at| at + 1);
        let after = units
            .get(at.offset + 1..)
            .and_then(|rest| rest.iter().position(is_end));
        let end = after.map_or(units.len(), |after| at.offset + 1 + after);
        let line = String::from_utf16_lossy(&units[start.min(end)..end]);
        let text = format!("{text} {} ({}:{})", called(&node.kind), at.line, at.column);
        let sign = format!("{}^", "~".repeat(at.column - 1));
        self.log.push(format!("{text}\n{line}\n{sign}"));
        for text in [text, line, sign] {
            self.out.text(owner, text);
            self.out.line_break(owner);
        }
    }

    /// `compileBlockContext`.
    pub fn blocks(&mut self, children: &[Node], parent: Parent<'_>) -> Done {
        let mut before: Option<BlockId> = None;
        for child in children {
            let block = match &child.kind {
                Kind::ThematicBreak => {
                    let mut line = Block::new(Shown::Line);
                    (line.margin.top, line.margin.bottom) = (SPACING, SPACING);
                    Some(self.out.block(line))
                }
                Kind::List { ordered, start, .. } => Some(self.list(child, *ordered, *start)?),
                Kind::Code { value, .. } => {
                    let mut paragraph = Block {
                        style: CODE,
                        ..Block::text()
                    };
                    paragraph.margin.left = 5;
                    let paragraph = self.out.block(paragraph);
                    self.out.text(Owner::Block(paragraph), value.as_str());
                    Some(paragraph)
                }
                Kind::Heading(depth) => {
                    let heading = self.out.block(Block::heading(*depth));
                    self.texts(&child.children, Owner::Block(heading))?;
                    Some(heading)
                }
                Kind::Blockquote => Some(self.quote(child)?),
                Kind::Paragraph => {
                    let paragraph = self.out.block(Block::text());
                    self.texts(&child.children, Owner::Block(paragraph))?;
                    let margin = &mut self.out[paragraph].margin;
                    (margin.top, margin.bottom) = (SPACING, SPACING);
                    Some(paragraph)
                }
                Kind::Yaml(_) => None,
                Kind::Table(align) => Some(self.table(child, align)?),
                Kind::Block(tag) => {
                    let known = self.block_tag(tag.name.as_deref(), child, parent)?;
                    (!known)
                        .then(|| self.error_block("Unhandled MDX element in block context", child))
                }
                Kind::Text(_)
                | Kind::Emphasis
                | Kind::Strong
                | Kind::Delete
                | Kind::InlineCode(_)
                | Kind::Break
                | Kind::Link { .. }
                | Kind::LinkReference { .. }
                | Kind::Image { .. }
                | Kind::ImageReference { .. }
                | Kind::Inline(_) => {
                    if let Some(before) = before.filter(|before| self.out.is_text(*before)) {
                        self.line(child, Owner::Block(before))?;
                        continue;
                    }
                    let paragraph = self.out.block(Block::text());
                    self.line(child, Owner::Block(paragraph))?;
                    Some(paragraph)
                }
                Kind::Root
                | Kind::ListItem { .. }
                | Kind::Definition { .. }
                | Kind::TableRow
                | Kind::TableCell => {
                    Some(self.error_block("Unhandled Markdown node in block context", child))
                }
            };
            if let Some(block) = block {
                self.out[block].source = source(child);
                self.append(parent, block)?;
            }
            before = block;
        }
        Ok(())
    }

    fn quote(&mut self, node: &Node) -> Done<BlockId> {
        let mut quote = Block::holder(Shape::Column);
        (quote.margin.top, quote.margin.bottom) = (SPACING, SPACING);
        if let Shown::Box(holder) = &mut quote.kind {
            holder.background = Some(Color::Named(Name::BlockquoteBackground));
            holder.padding = Sides {
                left: 10,
                ..Sides::all(5)
            };
        }
        let quote = self.out.block(quote);
        self.blocks(&node.children, Parent::In(quote))?;
        let ends = |children: &[BlockId]| children.first().copied().zip(children.last().copied());
        if let Some((first, last)) = ends(self.out.children(quote)) {
            if self.out.is_text(first) {
                self.out[first].margin.top = 0;
            }
            if self.out.is_text(last) {
                self.out[last].margin.bottom = 0;
            }
        }
        Ok(quote)
    }

    fn list(&mut self, node: &Node, ordered: bool, start: i32) -> Done<BlockId> {
        let list = self
            .out
            .block(Block::holder(Shape::List { ordered, start }));
        for child in &node.children {
            if !matches!(child.kind, Kind::ListItem { .. }) {
                self.wrong(
                    Sink::Blocks(Parent::In(list)),
                    "Cannot handle list content",
                    child,
                )?;
                continue;
            }
            let item = self.out.block(Block::holder(Shape::ListItem));
            self.blocks(&child.children, Parent::In(item))?;
            if let Some(first) = self.out.children(item).first().copied() {
                let margin = &mut self.out[first].margin;
                (margin.top, margin.bottom) = (0, 0);
            }
            self.out.append(Some(list), item);
        }
        Ok(list)
    }

    fn table(&mut self, node: &Node, align: &[Option<Align>]) -> Done<BlockId> {
        let mut table = Block::new(Shown::Table(Default::default()));
        table.margin.bottom = SPACING;
        let table = self.out.block(table);
        for (index, line) in node.children.iter().enumerate() {
            let row = self.out.row(table);
            if index == 0 {
                self.out[row].style.bold = Some(true);
            }
            for (column, content) in line.children.iter().enumerate() {
                let cell = self.out.cell(row);
                self.out[cell].style.align = match align.get(column).copied().flatten() {
                    Some(Align::Center) => Some(style::Align::Center),
                    Some(Align::Right) => Some(style::Align::Right),
                    _ => None,
                };
                self.blocks(&content.children, Parent::In(cell))?;
            }
        }
        Ok(table)
    }

    /// `compileFlowContext`.
    pub fn texts(&mut self, children: &[Node], owner: Owner) -> Done {
        children
            .iter()
            .try_for_each(|child| self.line(child, owner))
    }

    fn styled(&mut self, node: &Node, owner: Owner, style: Style) -> Done {
        // Its parent only gets it when it is full, but nothing in it says so to its parent.
        let span = self.out.span(owner, style);
        self.texts(&node.children, Owner::Piece(span))
    }

    /// `compileFlowContent`.
    fn line(&mut self, node: &Node, owner: Owner) -> Done {
        match &node.kind {
            Kind::Text(text) => {
                self.out.text(owner, text.as_str());
            }
            Kind::InlineCode(text) => {
                let piece = self.out.text(owner, text.as_str());
                self.out[piece].style = CODE;
            }
            Kind::Strong => self.styled(node, owner, BOLD)?,
            Kind::Emphasis => self.styled(node, owner, ITALIC)?,
            Kind::Delete => self.styled(node, owner, STRUCK)?,
            Kind::Break => self.out.line_break(owner),
            Kind::Link { url, title } => {
                let title = title.as_deref().unwrap_or_default();
                let link = self.link(url, title, owner, node)?;
                self.texts(&node.children, Owner::Piece(link))?;
                self.out.give(owner, link);
            }
            Kind::Image { url, title, .. } => {
                let picture = self.picture(url, title.clone())?;
                let block = self.out.block(Block::new(Shown::Picture(picture)));
                self.out.piece(
                    owner,
                    PieceKind::Block {
                        block,
                        float: Float::No,
                    },
                );
            }
            Kind::Inline(tag) => {
                if !self.inline_tag(tag.name.as_deref(), node, owner)? {
                    self.error(owner, "Unhandled MDX element in flow context", node);
                }
            }
            _ => self.error(owner, "Unhandled Markdown node in flow context", node),
        }
        Ok(())
    }

    /// `compileLink`, without what stands in it. What is wrong with its address stands before it.
    pub fn link(&mut self, address: &str, title: &str, owner: Owner, node: &Node) -> Done<PieceId> {
        let tooltip = (!title.is_empty()).then(|| Tooltip::Lines(vec![Text::literal(title)]));
        let mut link = Link::Dead;
        if !address.is_empty() {
            let target = ids::follow(address, self.page, |page| self.guide.page(page).is_some());
            match target {
                Target::Page(anchor) => link = Link::Page(anchor),
                Target::Outside(address) => link = Link::Outside(address),
                Target::Wrong(why) => self.error(owner, why, node),
            }
        }
        Ok(self.out.loose_link(tooltip, link))
    }

    /// `compileImage`.
    pub fn picture(&mut self, address: &str, title: Option<String>) -> Done<Picture> {
        let mut picture = Picture {
            id: None,
            size: Size { w: 32, h: 32 },
            title,
        };
        match ids::resolve_link(address, self.page) {
            Ok(id) => match self.files.file(&id) {
                Some(file) => match self.game.picture_size(&file) {
                    Some(size) => (picture.id, picture.size) = (Some(id.into()), size),
                    None => self.log.push(format!("Failed to get image {id}")),
                },
                None => {
                    self.log.push(format!("Couldn't find image {address}"));
                    picture.title = Some(format!("Missing image: {address}"));
                }
            },
            // The original stops the whole page when it can't read the address (B106).
            Err(_) => {
                self.log.push(format!("Invalid image id: {address}"));
                picture.title = Some(format!("Invalid image URL: {address}"));
            }
        }
        Ok(picture)
    }

    /// `appendComponent`: a text of the game, in the pieces it is made of. Its colours are left out, as in the original.
    pub fn game_text(&mut self, owner: Owner, text: &Text) {
        for piece in self.pieces(text) {
            self.out.text(owner, piece);
        }
    }

    fn pieces(&self, text: &Text) -> Vec<String> {
        use mod_api::text::TextContent;
        const MARK: char = '\u{F8F0}';
        let mut own = text.clone();
        own.children.clear();
        let mut out = Vec::new();
        match &mut own.content {
            TextContent::Translatable { arguments, .. } if !arguments.is_empty() => {
                // Marks in the place of what is filled in tell where that goes.
                let inside = std::mem::take(arguments);
                *arguments = (0..inside.len())
                    .map(|index| Text::literal(format!("{MARK}{index}{MARK}")))
                    .collect();
                for (index, piece) in self.game.say(&own).split(MARK).enumerate() {
                    if index % 2 == 0 {
                        if !piece.is_empty() {
                            out.push(piece.to_owned());
                        }
                    } else if let Some(inside) = piece
                        .parse()
                        .ok()
                        .and_then(|index: usize| inside.get(index))
                    {
                        out.extend(self.pieces(inside));
                    }
                }
            }
            _ => out.push(self.game.say(&own)),
        }
        for child in &text.children {
            out.extend(self.pieces(child));
        }
        out
    }
}
