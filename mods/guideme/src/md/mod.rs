//! Turns the text of a page into a tree of headings, paragraphs, tags and so on, as the original's own Markdown
//! library does (`guideme.libs.mdast`).

mod characters;
mod constructs;
mod engine;
mod entities;
mod resolve;
mod starts;
mod table;
mod tables;
mod tags;
mod tree;

pub use engine::Fail;

/// Reads a page.
pub fn parse(text: &str) -> Result<Node, Fail> {
    let p = engine::Parser::default();
    let document = p.create(None, None);
    p.write(document, engine::chunks(text));
    let mut events = p.of(document).events.take();
    while !p.failed() && !resolve::subtokenize(&p, &mut events) {}
    if let Some(fail) = p.fail.take() {
        return Err(fail);
    }
    tree::build(&p, events)
}

/// A place in the text of a page. Lines and columns count from one, `offset` from zero, columns in Java's characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Point {
    pub line: usize,
    pub column: usize,
    pub offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub start: Point,
    pub end: Point,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reference {
    Shortcut,
    Collapsed,
    Full,
}

/// The value of an attribute of a tag: `a="text"` or `a={expression}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Expression(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attribute {
    Named {
        name: String,
        value: Option<Value>,
    },
    /// `{...others}`, which the original reads and then refuses.
    Spread(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Tag {
    pub name: Option<String>,
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Root,
    Heading(u8),
    Paragraph,
    Text(String),
    Emphasis,
    Strong,
    Delete,
    InlineCode(String),
    Code {
        value: String,
        lang: Option<String>,
        meta: Option<String>,
    },
    Break,
    ThematicBreak,
    Blockquote,
    List {
        ordered: bool,
        start: i32,
        spread: bool,
    },
    ListItem {
        spread: bool,
    },
    Link {
        url: String,
        title: Option<String>,
    },
    LinkReference {
        kind: Reference,
        identifier: String,
        label: Option<String>,
    },
    Image {
        url: String,
        title: Option<String>,
        alt: String,
    },
    ImageReference {
        kind: Reference,
        identifier: String,
        label: Option<String>,
        alt: String,
    },
    Definition {
        url: String,
        title: Option<String>,
        identifier: String,
        label: Option<String>,
    },
    Table(Vec<Option<Align>>),
    TableRow,
    TableCell,
    Yaml(String),
    /// A tag that stands on its own lines.
    Block(Tag),
    /// A tag in the middle of a line.
    Inline(Tag),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: Kind,
    pub children: Vec<Node>,
    pub span: Option<Span>,
}

impl Node {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            children: Vec::new(),
            span: None,
        }
    }

    pub fn with(kind: Kind, children: Vec<Node>) -> Self {
        Self {
            kind,
            children,
            span: None,
        }
    }

    pub fn text(value: impl Into<String>) -> Self {
        Self::new(Kind::Text(value.into()))
    }

    /// The tag this node is, on its own lines or in one.
    pub fn tag(&self) -> Option<&Tag> {
        match &self.kind {
            Kind::Block(tag) | Kind::Inline(tag) => Some(tag),
            _ => None,
        }
    }

    /// All text below this node, without anything around it. Pictures have none.
    pub fn to_text(&self, out: &mut String) {
        match &self.kind {
            Kind::Text(value) | Kind::InlineCode(value) | Kind::Code { value, .. } => {
                out.push_str(value)
            }
            Kind::Definition { label, .. } => out.push_str(label.as_deref().unwrap_or("null")),
            _ => self.children.iter().for_each(|child| child.to_text(out)),
        }
    }
}

#[cfg(test)]
mod beside_java;
