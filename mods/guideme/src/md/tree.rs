//! From the pieces of a page to its tree. A port of `MdastCompiler` and the extensions the original gives it.

use super::constructs::normalized;
use super::engine::{self, Event, Fail, Parser, Token, TokenId};
use super::{Attribute, Kind, Node, Point, Reference, Span, Tag, Value, tables};

/// A node while the tree is being built. Nodes know their children by number, because the one that is open last is
/// still being changed.
struct Branch {
    kind: What,
    children: Vec<usize>,
    span: Span,
}

enum What {
    Node(Kind),
    /// Collects text and nodes until it is known where they belong.
    Fragment,
    /// A link or picture whose brackets aren't read to the end.
    Link(Target),
    Image(Target),
}

#[derive(Default)]
struct Target {
    url: String,
    title: Option<String>,
    alt: String,
    label: Option<String>,
    identifier: String,
}

#[derive(Clone)]
struct OpenTag {
    tag: Tag,
    close: bool,
    self_closing: bool,
    start: Point,
    end: Point,
}

impl OpenTag {
    fn short(&self) -> String {
        format!(
            "<{}{}>",
            if self.close { "/" } else { "" },
            self.tag.name.as_deref().unwrap_or_default()
        )
    }
}

struct Tree<'a> {
    p: &'a Parser,
    all: Vec<Branch>,
    stack: Vec<usize>,
    /// The pieces that are open, and whether each is a tag, which has other words for what is wrong.
    open: Vec<(TokenId, bool)>,
    first_item_value: bool,
    in_code: bool,
    in_underlined: bool,
    at_break: bool,
    in_reference: bool,
    in_table: bool,
    reference: Option<Reference>,
    number_base: Option<u32>,
    tag: Option<OpenTag>,
    tags: Vec<OpenTag>,
}

type Done<T = ()> = Result<T, Fail>;

fn crash<T>(why: impl Into<String>) -> Done<T> {
    Err(Fail::Crash(why.into()))
}

fn between(start: Point, end: Point) -> String {
    format!(
        "{}:{}-{}:{}",
        start.line, start.column, end.line, end.column
    )
}

fn flow(kind: &What) -> bool {
    matches!(
        kind,
        What::Node(
            Kind::Blockquote
                | Kind::Heading(_)
                | Kind::List { .. }
                | Kind::Block(_)
                | Kind::Table(_)
                | Kind::ThematicBreak
                | Kind::Code { .. }
                | Kind::Definition { .. }
                | Kind::Paragraph
        )
    )
}

fn in_line(kind: &What) -> bool {
    static_in_line(kind)
        || matches!(
            kind,
            What::Link(_) | What::Node(Kind::Link { .. } | Kind::LinkReference { .. })
        )
}

fn static_in_line(kind: &What) -> bool {
    matches!(
        kind,
        What::Image(_)
            | What::Node(
                Kind::Text(_)
                    | Kind::Image { .. }
                    | Kind::ImageReference { .. }
                    | Kind::Emphasis
                    | Kind::Strong
                    | Kind::Delete
                    | Kind::InlineCode(_)
                    | Kind::Break
                    | Kind::Inline(_)
            )
    )
}

/// The original refuses other children with an exception.
fn may_hold(parent: &What, child: &What) -> bool {
    match parent {
        What::Fragment => in_line(child),
        What::Link(_) => static_in_line(child),
        What::Image(_) => false,
        What::Node(kind) => match kind {
            Kind::Root => !matches!(child, What::Fragment),
            Kind::Heading(_)
            | Kind::Paragraph
            | Kind::Emphasis
            | Kind::Strong
            | Kind::Delete
            | Kind::TableCell
            | Kind::Inline(_) => in_line(child),
            Kind::Link { .. } | Kind::LinkReference { .. } => static_in_line(child),
            Kind::Blockquote | Kind::ListItem { .. } | Kind::Block(_) => flow(child),
            Kind::List { .. } => matches!(child, What::Node(Kind::ListItem { .. })),
            Kind::Table(_) => matches!(child, What::Node(Kind::TableRow)),
            Kind::TableRow => matches!(child, What::Node(Kind::TableCell)),
            _ => false,
        },
    }
}

/// `&#38;`, where only Java's first 16 bits count.
fn numeric(digits: &str, base: u32) -> Done<String> {
    let Ok(code) = i32::from_str_radix(digits, base) else {
        return crash("not a number");
    };
    let invalid = code < 9
        || code == 11
        || (code > 13 && code < 32)
        || (code > 126 && code < 160)
        || (code > 55295 && code < 57344)
        || (code > 64975 && code < 65008)
        || matches!(code & 65535, 65534 | 65535)
        || code > 0x10_ffff;
    Ok(if invalid {
        "\u{fffd}".to_owned()
    } else {
        engine::string(&[code as u16])
    })
}

/// `DecodeString`: resolves `\*` and `&amp;`.
fn decoded(text: &str) -> Done<String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['\\', '&']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let after = &rest[1..];
        let found = if rest.starts_with('\\') {
            after
                .chars()
                .next()
                .filter(char::is_ascii_punctuation)
                .map(|c| (2, c.to_string()))
        } else {
            reference(after)?.map(|(length, value)| (length + 1, value))
        };
        let Some((length, value)) = found else {
            out.push_str(&rest[..1]);
            rest = after;
            continue;
        };
        if value == "\\" || value == "$" {
            // Java's `replaceAll` takes these for signs of its own.
            return crash("character to be escaped is missing");
        }
        out.push_str(&value);
        rest = &rest[length..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The length and meaning of `amp;`, when it is one.
fn reference(text: &str) -> Done<Option<(usize, String)>> {
    let Some(end) = text.find(';') else {
        return Ok(None);
    };
    let name = &text[..end];
    if let Some(number) = name.strip_prefix('#') {
        let hex = number.strip_prefix(['x', 'X']);
        let (digits, base, most) = hex.map_or((number, 10, 7), |hex| (hex, 16, 6));
        if digits.is_empty() || digits.len() > most || !digits.chars().all(|c| c.is_digit(base)) {
            return Ok(None);
        }
        return Ok(Some((end + 1, numeric(digits, base)?)));
    }
    if name.is_empty() || name.len() > 31 || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Ok(None);
    }
    let value = tables::entity(name).map_or_else(|| format!("&{name};"), str::to_owned);
    Ok(Some((end + 1, value)))
}

/// `ParseEntities`: the same for the attributes of tags, with rules of its own.
fn entities(text: &str) -> Done<String> {
    const WINDOWS: &str = "€\0‚ƒ„…†‡ˆ‰Š‹Œ\0Ž\0\0‘’“”•–—˜™š›œ\0žŸ";
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::new();
    let mut index = 0;
    while index < units.len() {
        let is = |at: usize, signs: &str| {
            units
                .get(at)
                .is_some_and(|unit| signs.chars().any(|sign| sign as u32 == u32::from(*unit)))
        };
        if !is(index, "&") || index + 1 >= units.len() || is(index + 1, "\t\n\u{c} &<") {
            out.push(units[index]);
            index += 1;
            continue;
        }
        let mut end = index + 1;
        let mut base = 0;
        if is(end, "#") {
            end += 1;
            if end >= units.len() {
                return crash("index out of bounds");
            }
            base = 10;
            if is(end, "xX") {
                end += 1;
                base = 16;
            }
        }
        let from = end;
        let fits = |unit: u16| {
            char::from_u32(u32::from(unit)).is_some_and(|c| {
                if base == 0 {
                    c.is_ascii_alphanumeric()
                } else {
                    c.is_digit(base)
                }
            })
        };
        while end < units.len() && fits(units[end]) {
            end += 1;
        }
        let name = engine::string(&units[from..end]);
        let mut value = None;
        if is(end, ";") {
            end += 1;
            value = if base == 0 {
                tables::entity(&name).map(str::to_owned)
            } else {
                let Ok(code) = i32::from_str_radix(&name, base) else {
                    return crash("not a number");
                };
                let windows = usize::try_from(code - 128)
                    .ok()
                    .and_then(|at| WINDOWS.chars().nth(at));
                let c = match windows {
                    Some(c) if c != '\0' => Some(c),
                    _ => char::from_u32(code as u32).filter(|c| *c != '\0'),
                };
                Some(c.unwrap_or('\u{fffd}').to_string())
            };
        }
        match value {
            Some(value) => out.extend(value.encode_utf16()),
            None => out.extend_from_slice(&units[index..end]),
        }
        index = end;
    }
    Ok(engine::string(&out))
}

/// One line end less at both sides.
fn without_outer_line_ends(text: &str) -> &str {
    let text = text
        .strip_prefix("\r\n")
        .or_else(|| text.strip_prefix(['\n', '\r']))
        .unwrap_or(text);
    text.strip_suffix("\r\n")
        .or_else(|| text.strip_suffix(['\n', '\r']))
        .unwrap_or(text)
}

impl Tree<'_> {
    fn start(&self, token: TokenId) -> Point {
        self.p.start(token).point()
    }

    fn end(&self, token: TokenId) -> Point {
        self.p.end(token).point()
    }

    /// Where a piece begins and ends, as the original writes it.
    fn place(&self, token: TokenId) -> String {
        between(self.start(token), self.end(token))
    }

    fn written(&self, event: Event) -> String {
        engine::string(&self.p.slice(event.of, event.token, false))
    }

    fn top(&self) -> Done<usize> {
        self.stack
            .last()
            .copied()
            .map_or_else(|| crash("index out of bounds"), Ok)
    }

    fn add(&mut self, parent: usize, child: usize) -> Done {
        if !may_hold(&self.all[parent].kind, &self.all[child].kind) {
            return crash("Cannot add a node");
        }
        self.all[parent].children.push(child);
        Ok(())
    }

    fn make(&mut self, kind: What, at: Point) -> usize {
        self.all.push(Branch {
            kind,
            children: Vec::new(),
            span: Span { start: at, end: at },
        });
        self.all.len() - 1
    }

    fn buffer(&mut self) {
        let fragment = self.make(What::Fragment, Point::default());
        self.stack.push(fragment);
    }

    fn enter_with(&mut self, kind: What, token: TokenId, tag: bool) -> Done {
        let parent = self.top()?;
        let node = self.make(kind, self.start(token));
        self.add(parent, node)?;
        self.stack.push(node);
        self.open.push((token, tag));
        Ok(())
    }

    fn enter(&mut self, kind: Kind, token: TokenId) -> Done {
        self.enter_with(What::Node(kind), token, false)
    }

    fn exit(&mut self, token: TokenId, tag: bool) -> Done {
        let Some(node) = self.stack.pop() else {
            return crash("expected `node`");
        };
        let Some((open, open_tag)) = self.open.pop() else {
            return crash("Cannot close: it's not open");
        };
        if self.p.kind(open) != self.p.kind(token) {
            if tag {
                let kind = self.p.kind(open);
                let message = format!(
                    "Expected the closing tag `{}` either after the end of `{kind}` ({}:{}) or another opening tag after the start of `{kind}` ({}:{})",
                    self.current_tag()?.short(),
                    self.end(open).line,
                    self.end(open).column,
                    self.start(open).line,
                    self.start(open).column,
                );
                return Err(Fail::Page {
                    message,
                    at: Some(self.start(token)),
                });
            }
            return self.still_open(Some(token), open, open_tag);
        }
        if matches!(self.all[node].kind, What::Fragment) {
            return crash("unexpected fragment `exit`ed");
        }
        self.all[node].span.end = self.end(token);
        Ok(())
    }

    fn still_open(&mut self, closing: Option<TokenId>, open: TokenId, tag: bool) -> Done {
        if !tag {
            return crash("Cannot close: a different token is open");
        }
        let before = closing.map(|token| format!(" before the end of `{}`", self.p.kind(token)));
        let message = format!(
            "Expected a closing tag for `{}` ({}){}",
            self.current_tag()?.short(),
            self.place(open),
            before.unwrap_or_default()
        );
        Err(Fail::Page {
            message,
            at: closing.map(|token| self.start(token)),
        })
    }

    fn text_of(&self, node: usize, out: &mut String) {
        let own = &self.all[node];
        match &own.kind {
            What::Node(Kind::Text(value) | Kind::InlineCode(value) | Kind::Code { value, .. }) => {
                out.push_str(value)
            }
            What::Node(Kind::Definition { label, .. }) => {
                out.push_str(label.as_deref().unwrap_or("null"))
            }
            _ => own
                .children
                .iter()
                .for_each(|child| self.text_of(*child, out)),
        }
    }

    /// Takes the text out of the last collection.
    fn resume(&mut self) -> Done<String> {
        let Some(node) = self.stack.pop() else {
            return crash("nothing to resume");
        };
        let mut out = String::new();
        self.text_of(node, &mut out);
        Ok(out)
    }

    fn enter_data(&mut self, token: TokenId) -> Done {
        let parent = self.top()?;
        if matches!(self.all[parent].kind, What::Image(_)) || !self.is_parent(parent) {
            return crash("not a parent");
        }
        let last = self.all[parent].children.last().copied();
        let text = match last {
            Some(last) if matches!(self.all[last].kind, What::Node(Kind::Text(_))) => last,
            _ => {
                let text = self.make(What::Node(Kind::Text(String::new())), self.start(token));
                self.add(parent, text)?;
                text
            }
        };
        self.stack.push(text);
        Ok(())
    }

    fn is_parent(&self, node: usize) -> bool {
        !matches!(
            self.all[node].kind,
            What::Image(_)
                | What::Node(
                    Kind::Text(_)
                        | Kind::InlineCode(_)
                        | Kind::Code { .. }
                        | Kind::Break
                        | Kind::ThematicBreak
                        | Kind::Image { .. }
                        | Kind::ImageReference { .. }
                        | Kind::Definition { .. }
                        | Kind::Yaml(_)
                )
        )
    }

    fn append(&mut self, value: &str, token: TokenId) -> Done {
        let end = self.end(token);
        let Some(node) = self.stack.pop() else {
            return crash("expected a `node` to be on the stack");
        };
        let own = &mut self.all[node];
        let What::Node(Kind::Text(text) | Kind::InlineCode(text) | Kind::Code { value: text, .. }) =
            &mut own.kind
        else {
            return crash("expected a `literal` to be on the stack");
        };
        text.push_str(value);
        own.span.end = end;
        Ok(())
    }

    fn data(&mut self, event: Event) -> Done {
        self.enter_data(event.token)?;
        self.append(&self.written(event), event.token)
    }

    fn line_ending(&mut self, event: Event) -> Done {
        let parent = self.top()?;
        if self.at_break {
            let Some(last) = self.all[parent].children.last().copied() else {
                return crash("index out of bounds");
            };
            self.all[last].span.end = self.end(event.token);
            self.at_break = false;
            return Ok(());
        }
        let keeps = matches!(
            self.all[parent].kind,
            What::Fragment
                | What::Node(
                    Kind::Emphasis
                        | Kind::Heading(_)
                        | Kind::Paragraph
                        | Kind::Strong
                        | Kind::Delete
                        | Kind::Inline(_)
                )
        );
        if !self.in_underlined && keeps {
            self.data(event)
        } else {
            Ok(())
        }
    }

    /// The link or picture that is open last.
    fn target(&mut self) -> Done<Option<&mut Target>> {
        let node = self.top()?;
        Ok(match &mut self.all[node].kind {
            What::Link(target) | What::Image(target) => Some(target),
            _ => None,
        })
    }

    /// Now it is known whether it has an address or refers to one.
    fn finish_target(&mut self) -> Done {
        let node = self.top()?;
        let own = &mut self.all[node];
        let image = matches!(own.kind, What::Image(_));
        let (What::Link(target) | What::Image(target)) = &mut own.kind else {
            return Ok(());
        };
        let Target {
            url,
            title,
            alt,
            label,
            identifier,
        } = std::mem::take(target);
        let kind = self.reference.unwrap_or(Reference::Shortcut);
        own.kind = What::Node(match (self.in_reference, image) {
            (true, false) => Kind::LinkReference {
                kind,
                identifier,
                label,
            },
            (true, true) => Kind::ImageReference {
                kind,
                identifier,
                label,
                alt,
            },
            (false, false) => Kind::Link { url, title },
            (false, true) => Kind::Image { url, title, alt },
        });
        self.reference = None;
        Ok(())
    }

    fn definition(
        &mut self,
        how: impl FnOnce(&mut String, &mut Option<String>, &mut String, &mut Option<String>),
    ) -> Done {
        let node = self.top()?;
        let What::Node(Kind::Definition {
            url,
            title,
            identifier,
            label,
        }) = &mut self.all[node].kind
        else {
            return crash("not a definition");
        };
        how(url, title, identifier, label);
        Ok(())
    }

    fn code(
        &mut self,
        how: impl FnOnce(&mut String, &mut Option<String>, &mut Option<String>),
    ) -> Done {
        let node = self.top()?;
        let What::Node(Kind::Code { value, lang, meta }) = &mut self.all[node].kind else {
            return crash("not code");
        };
        how(value, lang, meta);
        Ok(())
    }

    fn heading(&mut self) -> Done<&mut u8> {
        let node = self.top()?;
        match &mut self.all[node].kind {
            What::Node(Kind::Heading(depth)) => Ok(depth),
            _ => crash("not a heading"),
        }
    }

    fn identifier(&self, event: Event) -> String {
        normalized(&self.p.slice(event.of, event.token, false)).to_lowercase()
    }

    fn label_text(&mut self, event: Event) -> Done {
        let identifier = self.identifier(event);
        let label = decoded(&self.written(event))?;
        for node in self.stack.iter().rev().skip(1) {
            if let What::Link(target) | What::Image(target) = &mut self.all[*node].kind {
                target.label = Some(label);
                target.identifier = identifier;
                return Ok(());
            }
        }
        crash("Couldn't find reference on the stack to close")
    }

    fn label(&mut self) -> Done {
        let fragment = self.top()?;
        let value = self.resume()?;
        let node = self.top()?;
        self.in_reference = true;
        let holds = self.is_parent(fragment);
        match &mut self.all[node].kind {
            What::Link(_) | What::Node(Kind::Link { .. }) if holds => {
                for child in self.all[fragment].children.clone() {
                    self.add(node, child)?;
                }
            }
            What::Image(target) => target.alt = value,
            _ => {}
        }
        Ok(())
    }

    fn enter_event(&mut self, event: Event) -> Done {
        let token = event.token;
        let kind = self.p.kind(token);
        if let Some(part) = tag_part(kind) {
            return self.enter_tag_part(part, token);
        }
        match kind {
            "atxHeading" | "setextHeading" => self.enter(Kind::Heading(0), token),
            "blockQuote" => self.enter(Kind::Blockquote, token),
            "characterEscape" | "characterReference" | "codeTextData" | "data"
            | "codeFlowValue" => self.enter_data(token),
            "codeFenced" => self.enter(
                Kind::Code {
                    value: String::new(),
                    lang: None,
                    meta: None,
                },
                token,
            ),
            "codeFencedFenceInfo"
            | "codeFencedFenceMeta"
            | "definitionDestinationString"
            | "definitionLabelString"
            | "definitionTitleString"
            | "label"
            | "referenceString"
            | "resourceDestinationString"
            | "resourceTitleString" => {
                self.buffer();
                Ok(())
            }
            "codeText" => {
                self.enter(Kind::InlineCode(String::new()), token)?;
                self.buffer();
                Ok(())
            }
            "definition" => {
                let kind = Kind::Definition {
                    url: String::new(),
                    title: None,
                    identifier: String::new(),
                    label: None,
                };
                self.enter(kind, token)
            }
            "emphasis" => self.enter(Kind::Emphasis, token),
            "hardBreakEscape" | "hardBreakTrailing" => self.enter(Kind::Break, token),
            "image" => self.enter_with(What::Image(Target::default()), token, false),
            "link" => self.enter_with(What::Link(Target::default()), token, false),
            "listItem" => {
                let spread = self.p.look(token, |token| token.spread);
                self.enter(Kind::ListItem { spread }, token)
            }
            "listItemValue" => self.item_value(event),
            "listOrdered" | "listUnordered" => {
                let ordered = kind == "listOrdered";
                let spread = self.p.look(token, |token| token.spread);
                self.enter(
                    Kind::List {
                        ordered,
                        start: 1,
                        spread,
                    },
                    token,
                )?;
                self.first_item_value |= ordered;
                Ok(())
            }
            "paragraph" => self.enter(Kind::Paragraph, token),
            "reference" => {
                self.reference = Some(Reference::Collapsed);
                Ok(())
            }
            "strong" => self.enter(Kind::Strong, token),
            "thematicBreak" => self.enter(Kind::ThematicBreak, token),
            "strikethrough" => self.enter(Kind::Delete, token),
            "table" => {
                let align = self.p.look(token, |token| token.align.clone());
                self.enter(Kind::Table(align), token)?;
                self.in_table = true;
                Ok(())
            }
            "tableRow" => self.enter(Kind::TableRow, token),
            "tableData" | "tableHeader" => self.enter(Kind::TableCell, token),
            "yaml" => {
                self.enter(Kind::Yaml(String::new()), token)?;
                self.buffer();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn item_value(&mut self, event: Event) -> Done {
        if !self.first_item_value {
            return Ok(());
        }
        let Ok(value) = self.written(event).parse() else {
            return crash("not a number");
        };
        let list = self.stack.len().checked_sub(2).map(|at| self.stack[at]);
        let Some(What::Node(Kind::List { start, .. })) = list.map(|list| &mut self.all[list].kind)
        else {
            return crash("not a list");
        };
        *start = value;
        self.first_item_value = false;
        Ok(())
    }

    fn exit_event(&mut self, event: Event) -> Done {
        let token = event.token;
        let kind = self.p.kind(token);
        if let Some(part) = tag_part(kind) {
            return self.exit_tag_part(part, event);
        }
        match kind {
            "atxHeading" | "blockQuote" | "definition" | "emphasis" | "listItem"
            | "listOrdered" | "listUnordered" | "paragraph" | "strong" | "thematicBreak"
            | "strikethrough" | "tableRow" | "tableData" | "tableHeader" => self.exit(token, false),
            "atxHeadingSequence" => {
                let length = self.written(event).encode_utf16().count();
                let depth = self.heading()?;
                if *depth == 0 {
                    if !(1..=6).contains(&length) {
                        return crash("expected `depth` between `1` and `6`");
                    }
                    *depth = length as u8;
                }
                Ok(())
            }
            "characterEscapeValue" | "codeFlowValue" | "codeTextData" | "data" => {
                self.append(&self.written(event), token)
            }
            "characterReferenceMarkerHexadecimal" => {
                self.number_base = Some(16);
                Ok(())
            }
            "characterReferenceMarkerNumeric" => {
                self.number_base = Some(10);
                Ok(())
            }
            "characterReferenceValue" => {
                let name = self.written(event);
                let value = match self.number_base.take() {
                    Some(base) => numeric(&name, base)?,
                    None => tables::entity(&name).unwrap_or("null").to_owned(),
                };
                self.append(&value, token)
            }
            "codeFenced" => {
                let data = self.resume()?;
                self.code(|value, _, _| *value = without_outer_line_ends(&data).to_owned())?;
                self.in_code = false;
                self.exit(token, false)
            }
            "codeFencedFence" => {
                if !self.in_code {
                    self.buffer();
                    self.in_code = true;
                }
                Ok(())
            }
            "codeFencedFenceInfo" => {
                let data = self.resume()?;
                self.code(|_, lang, _| *lang = Some(data))
            }
            "codeFencedFenceMeta" => {
                let data = self.resume()?;
                self.code(|_, _, meta| *meta = Some(data))
            }
            "codeText" => {
                let mut data = self.resume()?;
                if self.in_table {
                    data = without_escaped_pipes(&data);
                }
                let node = self.top()?;
                let What::Node(Kind::InlineCode(value)) = &mut self.all[node].kind else {
                    return crash("not code");
                };
                *value = data;
                self.exit(token, false)
            }
            "definitionDestinationString" => {
                let data = self.resume()?;
                self.definition(|url, _, _, _| *url = data)
            }
            "definitionLabelString" => {
                let data = self.resume()?;
                let name = self.identifier(event);
                self.definition(|_, _, identifier, label| {
                    *identifier = name;
                    *label = Some(data);
                })
            }
            "definitionTitleString" => {
                let data = self.resume()?;
                self.definition(|_, title, _, _| *title = Some(data))
            }
            "hardBreakEscape" | "hardBreakTrailing" => {
                self.at_break = true;
                self.exit(token, false)
            }
            "image" | "link" => {
                self.finish_target()?;
                self.exit(token, false)
            }
            "label" => self.label(),
            "labelText" => self.label_text(event),
            "lineEnding" => self.line_ending(event),
            "referenceString" => {
                let data = self.resume()?;
                let name = self.identifier(event);
                let Some(target) = self.target()? else {
                    return crash("Expected a link or image reference");
                };
                target.label = Some(data);
                target.identifier = name;
                self.reference = Some(Reference::Full);
                Ok(())
            }
            "resourceDestinationString" => {
                let data = self.resume()?;
                if let Some(target) = self.target()? {
                    target.url = data;
                }
                Ok(())
            }
            "resourceTitleString" => {
                let data = self.resume()?;
                let Some(target) = self.target()? else {
                    return crash("not a link or picture");
                };
                target.title = Some(data);
                Ok(())
            }
            "resource" => {
                self.in_reference = false;
                Ok(())
            }
            "setextHeading" => {
                self.in_underlined = false;
                self.exit(token, false)
            }
            "setextHeadingLineSequence" => {
                let first = self.written(event).starts_with('=');
                *self.heading()? = if first { 1 } else { 2 };
                Ok(())
            }
            "setextHeadingText" => {
                self.in_underlined = true;
                Ok(())
            }
            "table" => {
                self.exit(token, false)?;
                self.in_table = false;
                Ok(())
            }
            "yamlValue" => self.data(event),
            "yaml" => {
                let data = self.resume()?;
                let node = self.top()?;
                self.exit(token, false)?;
                let What::Node(Kind::Yaml(value)) = &mut self.all[node].kind else {
                    return crash("not front matter");
                };
                *value = without_outer_line_ends(&data).to_owned();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    // Tags

    fn current_tag(&mut self) -> Done<&mut OpenTag> {
        self.tag
            .as_mut()
            .map_or_else(|| crash("tag is missing from context"), Ok)
    }

    fn wrong(&self, message: &str, token: TokenId) -> Done {
        Err(Fail::Page {
            message: message.to_owned(),
            at: Some(self.start(token)),
        })
    }

    fn enter_tag_part(&mut self, part: &str, token: TokenId) -> Done {
        match part {
            "" => {
                let (start, end) = (self.start(token), self.end(token));
                self.tag = Some(OpenTag {
                    tag: Tag::default(),
                    close: false,
                    self_closing: false,
                    start,
                    end,
                });
                self.buffer();
            }
            "ClosingMarker" if self.tags.is_empty() => {
                return self.wrong(
                    "Unexpected closing slash `/` in tag, expected an open tag first",
                    token,
                );
            }
            "SelfClosingMarker" if self.current_tag()?.close => {
                let why =
                    "Unexpected self-closing slash `/` in closing tag, expected the end of the tag";
                return self.wrong(why, token);
            }
            "Attribute" | "ExpressionAttribute" => {
                if self.current_tag()?.close {
                    return self.wrong(
                        "Unexpected attribute in closing tag, expected the end of the tag",
                        token,
                    );
                }
                let spread = part == "ExpressionAttribute";
                self.current_tag()?.tag.attributes.push(if spread {
                    Attribute::Spread(String::new())
                } else {
                    Attribute::Named {
                        name: String::new(),
                        value: None,
                    }
                });
                if spread {
                    self.buffer();
                }
            }
            "AttributeValueLiteral" | "AttributeValueExpression" => self.buffer(),
            _ => {}
        }
        Ok(())
    }

    fn attribute(&mut self, how: impl FnOnce(&mut String, &mut Option<Value>)) -> Done {
        match self.current_tag()?.tag.attributes.last_mut() {
            Some(Attribute::Named { name, value }) => {
                how(name, value);
                Ok(())
            }
            _ => crash("not an attribute with a name"),
        }
    }

    fn exit_tag_part(&mut self, part: &str, event: Event) -> Done {
        let written = self.written(event);
        let more = |name: &mut Option<String>, sign: char| {
            let name = name.get_or_insert_with(|| "null".to_owned());
            name.push(sign);
            name.push_str(&written);
        };
        match part {
            "" => return self.end_tag(event.token),
            "ClosingMarker" => self.current_tag()?.close = true,
            "SelfClosingMarker" => self.current_tag()?.self_closing = true,
            "NamePrimary" => self.current_tag()?.tag.name = Some(written),
            "NameMember" => more(&mut self.current_tag()?.tag.name, '.'),
            "NameLocal" => more(&mut self.current_tag()?.tag.name, ':'),
            "ExpressionAttribute" => {
                let data = self.resume()?;
                let Some(Attribute::Spread(value)) = self.current_tag()?.tag.attributes.last_mut()
                else {
                    return crash("not a spread attribute");
                };
                *value = data;
            }
            "AttributeNamePrimary" => return self.attribute(|name, _| *name = written),
            "AttributeNameLocal" => {
                return self.attribute(|name, _| {
                    name.push(':');
                    name.push_str(&written);
                });
            }
            "AttributeValueLiteral" => {
                let data = entities(&self.resume()?)?;
                return self.attribute(|_, value| *value = Some(Value::Text(data)));
            }
            "AttributeValueExpression" => {
                let data = self.resume()?;
                return self.attribute(|_, value| *value = Some(Value::Expression(data)));
            }
            "ExpressionAttributeValue"
            | "AttributeValueLiteralValue"
            | "AttributeValueExpressionValue" => {
                return self.data(event);
            }
            _ => {}
        }
        Ok(())
    }

    fn end_tag(&mut self, token: TokenId) -> Done {
        let tag = self.current_tag()?.clone();
        if tag.close {
            let Some(last) = self.tags.last() else {
                return crash("no tag is open");
            };
            if last.tag.name != tag.tag.name {
                let message = format!(
                    "Unexpected closing tag `{}`, expected corresponding closing tag for `{}` ({})",
                    tag.short(),
                    last.short(),
                    between(last.start, last.end)
                );
                return self.wrong(&message, token);
            }
        }
        self.resume()?;
        if tag.close {
            self.tags.pop();
        } else {
            let inline = self.p.kind(token) == "mdxJsxTextTag";
            let kind = if inline {
                Kind::Inline(tag.tag.clone())
            } else {
                Kind::Block(tag.tag.clone())
            };
            self.enter_with(What::Node(kind), token, true)?;
        }
        if tag.close || tag.self_closing {
            return self.exit(token, true);
        }
        self.tags.push(tag);
        Ok(())
    }

    fn finished(&mut self, index: usize) -> Node {
        let own = &mut self.all[index];
        let kind = match std::mem::replace(&mut own.kind, What::Fragment) {
            What::Node(kind) => kind,
            _ => Kind::Root,
        };
        let span = Some(own.span);
        let children = std::mem::take(&mut own.children)
            .into_iter()
            .map(|child| self.finished(child))
            .collect();
        Node {
            kind,
            children,
            span,
        }
    }
}

/// Which part of a tag a piece is, with nothing for the whole tag.
fn tag_part(kind: &str) -> Option<&str> {
    kind.strip_prefix("mdxJsxFlowTag")
        .or_else(|| kind.strip_prefix("mdxJsxTextTag"))
}

/// In tables `\|` stands for `|`. The original also makes one `\` of two.
fn without_escaped_pipes(text: &str) -> String {
    let mut out = String::new();
    let mut signs = text.chars().peekable();
    while let Some(c) = signs.next() {
        match signs.peek() {
            Some(next @ ('\\' | '|')) if c == '\\' => {
                out.push(*next);
                signs.next();
            }
            _ => out.push(c),
        }
    }
    out
}

/// Puts the pieces of each list together to items. Gives back where the list ends now.
fn prepare_list(p: &Parser, events: &mut Vec<Event>, start: usize, mut length: usize) -> usize {
    let mut balance = -1;
    let mut list_spread = false;
    let mut item: Option<TokenId> = None;
    let mut first_blank: Option<usize> = None;
    let mut at_marker = false;
    let mut index = start;
    while index <= length {
        let event = events[index];
        let kind = p.kind(event.token);
        let list = matches!(kind, "listUnordered" | "listOrdered");
        match kind {
            "listUnordered" | "listOrdered" | "blockQuote" => {
                balance += if event.enter { 1 } else { -1 };
                at_marker = false;
            }
            "lineEndingBlank" => {
                if event.enter {
                    if item.is_some()
                        && !at_marker
                        && balance == 0
                        && first_blank.is_none_or(|at| at == 0)
                    {
                        first_blank = Some(index);
                    }
                    at_marker = false;
                }
            }
            "linePrefix"
            | "listItemValue"
            | "listItemMarker"
            | "listItemPrefix"
            | "listItemPrefixWhitespace" => {}
            _ => at_marker = false,
        }
        let next_item = balance == 0 && event.enter && kind == "listItemPrefix";
        if next_item || (balance == -1 && !event.enter && list) {
            if let Some(own) = item {
                let mut line: Option<usize> = None;
                for tail in (0..index).rev() {
                    let event = events[tail];
                    match p.kind(event.token) {
                        "lineEnding" | "lineEndingBlank" => {
                            if !event.enter {
                                continue;
                            }
                            if let Some(line) = line.filter(|line| *line != 0) {
                                p.change(events[line].token, |token| {
                                    token.kind = "lineEndingBlank"
                                });
                                list_spread = true;
                            }
                            p.change(event.token, |token| token.kind = "lineEnding");
                            line = Some(tail);
                        }
                        "linePrefix"
                        | "blockQuotePrefix"
                        | "blockQuotePrefixWhitespace"
                        | "blockQuoteMarker"
                        | "listItemIndent" => {}
                        _ => break,
                    }
                }
                let line = line.filter(|line| *line != 0);
                if first_blank
                    .is_some_and(|blank| blank != 0 && line.is_none_or(|line| blank < line))
                {
                    p.change(own, |token| token.spread = true);
                }
                let end =
                    line.map_or_else(|| p.end(event.token), |line| p.start(events[line].token));
                p.change(own, |token| token.end = Some(end));
                events.insert(
                    line.unwrap_or(index),
                    Event {
                        enter: false,
                        token: own,
                        of: event.of,
                    },
                );
                index += 1;
                length += 1;
            }
            if kind == "listItemPrefix" {
                let own = p.add(Token {
                    kind: "listItem",
                    start: p.start(event.token),
                    ..Token::default()
                });
                item = Some(own);
                events.insert(
                    index,
                    Event {
                        enter: true,
                        token: own,
                        of: event.of,
                    },
                );
                index += 1;
                length += 1;
                first_blank = None;
                at_marker = true;
            }
        }
        index += 1;
    }
    p.change(events[start].token, |token| token.spread = list_spread);
    length
}

pub fn build(p: &Parser, mut events: Vec<Event>) -> Done<Node> {
    let mut lists = Vec::new();
    let mut index = 0;
    while index < events.len() {
        if matches!(p.kind(events[index].token), "listOrdered" | "listUnordered") {
            if events[index].enter {
                lists.push(index);
            } else {
                let Some(start) = lists.pop() else {
                    return crash("expected list to be open");
                };
                index = prepare_list(p, &mut events, start, index);
            }
        }
        index += 1;
    }
    let mut tree = Tree {
        p,
        all: Vec::new(),
        stack: Vec::new(),
        open: Vec::new(),
        first_item_value: false,
        in_code: false,
        in_underlined: false,
        at_break: false,
        in_reference: false,
        in_table: false,
        reference: None,
        number_base: None,
        tag: None,
        tags: Vec::new(),
    };
    let nothing = Point {
        line: 1,
        column: 1,
        offset: 0,
    };
    let root = tree.make(
        What::Node(Kind::Root),
        events
            .first()
            .map_or(nothing, |first| tree.start(first.token)),
    );
    tree.stack.push(root);
    for event in &events {
        if event.enter {
            tree.enter_event(*event)?
        } else {
            tree.exit_event(*event)?
        }
        if let Some(fail) = p.fail.borrow().clone() {
            return Err(fail);
        }
    }
    if let Some((open, tag)) = tree.open.last().copied() {
        tree.still_open(None, open, tag)?;
    }
    if !events.is_empty() {
        let Some(last) = events.len().checked_sub(2) else {
            return crash("index out of bounds");
        };
        tree.all[root].span.end = tree.end(events[last].token);
    }
    Ok(tree.finished(root))
}
