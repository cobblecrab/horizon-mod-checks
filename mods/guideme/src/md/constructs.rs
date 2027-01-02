//! Every kind of Markdown that a guide's page can hold, but for tables and tags. Ports of
//! `guideme.libs.micromark.commonmark`, `factory` and `extensions`.

use super::engine::*;
use super::{resolve, table, tables, tags};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// What can begin where. The original also knows HTML, `<http://...>` and code by indenting, and leaves them out for
// guides.

pub fn document(code: Code) -> &'static [&'static Construct] {
    match u8::try_from(code) {
        Ok(b'*' | b'+' | b'-' | b'0'..=b'9') => const { &[&LIST] },
        Ok(b'>') => const { &[&QUOTE] },
        _ => &[],
    }
}

pub fn content_initial(code: Code) -> &'static [&'static Construct] {
    if code == i32::from(b'[') {
        const { &[&DEFINITION] }
    } else {
        &[]
    }
}

pub fn flow(code: Code) -> &'static [&'static Construct] {
    if code == EOF {
        return &[];
    }
    match u8::try_from(code) {
        Ok(b'#') => const { &[&HEADING, &table::TABLE] },
        Ok(b'*' | b'_') => const { &[&BREAK, &table::TABLE] },
        Ok(b'-') => const { &[&FRONT_MATTER, &UNDERLINE, &BREAK, &table::TABLE] },
        Ok(b'<') => const { &[&tags::BLOCK, &table::TABLE] },
        Ok(b'=') => const { &[&UNDERLINE, &table::TABLE] },
        Ok(b'`' | b'~') => const { &[&FENCED, &table::TABLE] },
        _ => const { &[&table::TABLE] },
    }
}

pub fn string(code: Code) -> &'static [&'static Construct] {
    match u8::try_from(code) {
        Ok(b'&') => const { &[&REFERENCE] },
        Ok(b'\\') => const { &[&ESCAPE] },
        _ => &[],
    }
}

pub fn text(code: Code) -> &'static [&'static Construct] {
    match code {
        CR | LF | CRLF => return const { &[&LINE_ENDING] },
        _ => {}
    }
    match u8::try_from(code) {
        Ok(b'!') => const { &[&LABEL_START_IMAGE] },
        Ok(b'&') => const { &[&REFERENCE] },
        Ok(b'*' | b'_') => const { &[&ATTENTION] },
        Ok(b'<') => const { &[&tags::INLINE] },
        Ok(b'[') => const { &[&LABEL_START_LINK] },
        Ok(b'\\') => const { &[&HARD_BREAK, &ESCAPE] },
        Ok(b']') => const { &[&LABEL_END] },
        Ok(b'`') => const { &[&CODE_TEXT] },
        Ok(b'~') => const { &[&STRIKETHROUGH] },
        _ => &[],
    }
}

/// `*`, `_` and `~` next to each other can be bold or crossed out together.
fn attention_marker(code: Code) -> bool {
    matches!(u8::try_from(code), Ok(b'*' | b'_' | b'~'))
}

pub fn is(code: Code, sign: char) -> bool {
    code == sign as Code
}

pub fn ascii_control(code: Code) -> bool {
    code != EOF && (code < 32 || code == 127)
}

pub fn alphanumeric(code: Code) -> bool {
    u8::try_from(code).is_ok_and(|code| code.is_ascii_alphanumeric())
}

pub fn digit(code: Code) -> bool {
    u8::try_from(code).is_ok_and(|code| code.is_ascii_digit())
}

fn hex_digit(code: Code) -> bool {
    u8::try_from(code).is_ok_and(|code| code.is_ascii_hexdigit())
}

fn punctuation(code: Code) -> bool {
    u8::try_from(code).is_ok_and(|code| code.is_ascii_punctuation())
}

/// 1 for blanks, 2 for punctuation, 0 for the rest.
fn group(code: Code) -> u8 {
    if code == EOF || line_ending_or_space(code) || tables::unicode_space(code) {
        1
    } else if punctuation(code) || tables::unicode_punctuation(code) {
        2
    } else {
        0
    }
}

pub fn normalized(name: &[u16]) -> String {
    let name = string_of(name);
    let words: Vec<&str> = name
        .split(['\t', '\n', '\r', ' '])
        .filter(|word| !word.is_empty())
        .collect();
    words
        .join(" ")
        .trim_matches(|c| c <= ' ')
        .to_lowercase()
        .to_uppercase()
}

fn string_of(units: &[u16]) -> String {
    super::engine::string(units)
}

fn ends(code: Code) -> bool {
    code == EOF || line_ending(code)
}

fn go(state: State) -> Next {
    Some(state)
}

// Pieces that several kinds share.

struct Spaces {
    id: TokenizerId,
    ok: State,
    kind: &'static str,
    limit: i32,
    size: Cell<i32>,
}

/// Up to `max - 1` spaces, or none at all.
pub fn spaces(id: TokenizerId, ok: State, kind: &'static str, max: Option<i32>) -> State {
    State::new(move |p, code| {
        if !space(code) {
            return ok(p, code);
        }
        let limit = max.map_or(i32::MAX, |max| max - 1);
        let own = Rc::new(Spaces {
            id,
            ok: ok.clone(),
            kind,
            limit,
            size: Cell::new(0),
        });
        p.enter(id, kind);
        own.prefix(p, code)
    })
}

impl Spaces {
    fn prefix(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if space(code) {
            let size = self.size.get();
            self.size.set(size + 1);
            if size < self.limit {
                p.consume(self.id, code);
                return go(state!(self.prefix));
            }
        }
        p.exit(self.id, self.kind);
        (self.ok)(p, code)
    }
}

/// Any blanks and line ends.
pub fn whitespace(id: TokenizerId, ok: State) -> State {
    fn step(id: TokenizerId, ok: State, seen: bool) -> State {
        State::new(move |p, code| {
            if line_ending(code) {
                p.mark(id, "lineEnding", code);
                return go(step(id, ok.clone(), true));
            }
            if space(code) {
                let kind = if seen { "linePrefix" } else { "lineSuffix" };
                return spaces(id, step(id, ok.clone(), seen), kind, None)(p, code);
            }
            ok(p, code)
        })
    }
    step(id, ok, false)
}

struct Destination {
    id: TokenizerId,
    ok: State,
    nok: State,
    /// The whole, `<...>`, its signs, without `<>`, and the text in it.
    kinds: [&'static str; 5],
    limit: i32,
    balance: Cell<i32>,
}

/// The address of a link.
fn destination(
    id: TokenizerId,
    ok: State,
    nok: State,
    kinds: [&'static str; 5],
    limit: i32,
) -> State {
    State::new(move |p, code| {
        let own = Rc::new(Destination {
            id,
            ok: ok.clone(),
            nok: nok.clone(),
            kinds,
            limit,
            balance: Cell::new(0),
        });
        own.start(p, code)
    })
}

impl Destination {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let [whole, literal, marker, raw, string] = self.kinds;
        if is(code, '<') {
            p.enter(self.id, whole);
            p.enter(self.id, literal);
            p.mark(self.id, marker, code);
            return go(state!(self.enclosed_before));
        }
        if code == EOF || is(code, ')') || ascii_control(code) {
            return (self.nok)(p, code);
        }
        p.enter(self.id, whole);
        p.enter(self.id, raw);
        p.enter(self.id, string);
        p.enter_chunk(self.id, "chunkString", Content::String);
        self.raw(p, code)
    }

    fn enclosed_before(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let [whole, literal, marker, _, string] = self.kinds;
        if is(code, '>') {
            p.mark(self.id, marker, code);
            p.exit(self.id, literal);
            p.exit(self.id, whole);
            return go(self.ok.clone());
        }
        p.enter(self.id, string);
        p.enter_chunk(self.id, "chunkString", Content::String);
        self.enclosed(p, code)
    }

    fn enclosed(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '>') {
            p.exit(self.id, "chunkString");
            p.exit(self.id, self.kinds[4]);
            return self.enclosed_before(p, code);
        }
        if ends(code) || is(code, '<') {
            return (self.nok)(p, code);
        }
        p.consume(self.id, code);
        go(if is(code, '\\') {
            state!(self.enclosed_escape)
        } else {
            state!(self.enclosed)
        })
    }

    fn enclosed_escape(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '<') || is(code, '>') || is(code, '\\') {
            p.consume(self.id, code);
            return go(state!(self.enclosed));
        }
        self.enclosed(p, code)
    }

    fn done(&self, p: &Parser, code: Code) -> Next {
        p.exit(self.id, "chunkString");
        p.exit(self.id, self.kinds[4]);
        p.exit(self.id, self.kinds[3]);
        p.exit(self.id, self.kinds[0]);
        (self.ok)(p, code)
    }

    fn raw(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '(') {
            self.balance.set(self.balance.get() + 1);
            if self.balance.get() > self.limit {
                return (self.nok)(p, code);
            }
            p.consume(self.id, code);
            return go(state!(self.raw));
        }
        if is(code, ')') {
            let balance = self.balance.get();
            self.balance.set(balance - 1);
            if balance == 0 {
                return self.done(p, code);
            }
            p.consume(self.id, code);
            return go(state!(self.raw));
        }
        if code == EOF || line_ending_or_space(code) {
            return if self.balance.get() != 0 {
                (self.nok)(p, code)
            } else {
                self.done(p, code)
            };
        }
        if ascii_control(code) {
            return (self.nok)(p, code);
        }
        p.consume(self.id, code);
        go(if is(code, '\\') {
            state!(self.raw_escape)
        } else {
            state!(self.raw)
        })
    }

    fn raw_escape(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '(') || is(code, ')') || is(code, '\\') {
            p.consume(self.id, code);
            return go(state!(self.raw));
        }
        self.raw(p, code)
    }
}

struct Label {
    id: TokenizerId,
    ok: State,
    nok: State,
    /// The whole, its signs and the text in it.
    kinds: [&'static str; 3],
    size: Cell<i32>,
    data: Cell<bool>,
}

const LABEL_MAX: i32 = 999;

/// `[name]`
fn label(id: TokenizerId, ok: State, nok: State, kinds: [&'static str; 3]) -> State {
    let own = Rc::new(Label {
        id,
        ok,
        nok,
        kinds,
        size: Cell::new(0),
        data: Cell::new(false),
    });
    state!(own.start)
}

impl Label {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.id, self.kinds[0]);
        p.mark(self.id, self.kinds[1], code);
        p.enter(self.id, self.kinds[2]);
        go(state!(self.at_break))
    }

    fn at_break(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF
            || is(code, '[')
            || (is(code, ']') && !self.data.get())
            || self.size.get() > LABEL_MAX
        {
            return (self.nok)(p, code);
        }
        if is(code, ']') {
            p.exit(self.id, self.kinds[2]);
            p.mark(self.id, self.kinds[1], code);
            p.exit(self.id, self.kinds[0]);
            return go(self.ok.clone());
        }
        if line_ending(code) {
            p.mark(self.id, "lineEnding", code);
            return go(state!(self.at_break));
        }
        p.enter_chunk(self.id, "chunkString", Content::String);
        self.label(p, code)
    }

    fn grown(&self) -> bool {
        let size = self.size.get();
        self.size.set(size + 1);
        size > LABEL_MAX
    }

    fn label(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) || is(code, '[') || is(code, ']') || self.grown() {
            p.exit(self.id, "chunkString");
            return self.at_break(p, code);
        }
        p.consume(self.id, code);
        self.data.set(self.data.get() || !space(code));
        go(if is(code, '\\') {
            state!(self.escape)
        } else {
            state!(self.label)
        })
    }

    fn escape(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '[') || is(code, '\\') || is(code, ']') {
            p.consume(self.id, code);
            self.size.set(self.size.get() + 1);
            return go(state!(self.label));
        }
        self.label(p, code)
    }
}

struct Title {
    id: TokenizerId,
    ok: State,
    nok: State,
    /// The whole, its signs and the text in it.
    kinds: [&'static str; 3],
    marker: Code,
}

/// The title of a link, in quotes or brackets.
fn title(id: TokenizerId, ok: State, nok: State, kinds: [&'static str; 3]) -> State {
    State::new(move |p, code| {
        let marker = if is(code, '(') { ')' as Code } else { code };
        let own = Rc::new(Title {
            id,
            ok: ok.clone(),
            nok: nok.clone(),
            kinds,
            marker,
        });
        p.enter(id, kinds[0]);
        p.mark(id, kinds[1], code);
        go(state!(own.at_first_break))
    })
}

impl Title {
    fn at_first_break(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == self.marker {
            p.mark(self.id, self.kinds[1], code);
            p.exit(self.id, self.kinds[0]);
            return go(self.ok.clone());
        }
        p.enter(self.id, self.kinds[2]);
        self.at_break(p, code)
    }

    fn at_break(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == self.marker {
            p.exit(self.id, self.kinds[2]);
            return self.at_first_break(p, code);
        }
        if code == EOF {
            return (self.nok)(p, code);
        }
        if line_ending(code) {
            p.mark(self.id, "lineEnding", code);
            return go(spaces(self.id, state!(self.at_break), "linePrefix", None));
        }
        p.enter_chunk(self.id, "chunkString", Content::String);
        self.title(p, code)
    }

    fn title(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == self.marker || ends(code) {
            p.exit(self.id, "chunkString");
            return self.at_break(p, code);
        }
        p.consume(self.id, code);
        go(if is(code, '\\') {
            state!(self.escape)
        } else {
            state!(self.title)
        })
    }

    fn escape(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == self.marker || is(code, '\\') {
            p.consume(self.id, code);
            return go(state!(self.title));
        }
        self.title(p, code)
    }
}

/// `ok` when the line ends here.
fn at_end(ok: State, nok: State) -> State {
    State::new(move |p, code| {
        if ends(code) {
            ok(p, code)
        } else {
            nok(p, code)
        }
    })
}

/// A line end, when the next line isn't one that only goes on because the writer was lazy.
pub static NON_LAZY_LINE: Construct = Construct::partial(|_, context, ok, nok| {
    let id = context.id;
    State::new(move |p, code| {
        p.mark(id, "lineEnding", code);
        let (ok, nok) = (ok.clone(), nok.clone());
        go(State::new(move |p, code| {
            if p.on_lazy_line(id) {
                nok(p, code)
            } else {
                ok(p, code)
            }
        }))
    })
});

// Blocks

pub static CONTAINER: Construct = Construct::new(|p, context, ok, nok| {
    spaces(
        context.id,
        p.attempt_any(context.id, document, ok, nok),
        "linePrefix",
        None,
    )
});

pub static BLANK_LINE: Construct = Construct::partial(|_, context, ok, nok| {
    spaces(context.id, at_end(ok, nok), "linePrefix", None)
});

pub static CONTENT: Construct = {
    let mut own = Construct::new(|_, context, ok, _| {
        let own = Rc::new(Contents {
            id: context.id,
            ok,
            previous: Cell::new(0),
        });
        state!(own.start)
    });
    own.resolve = Some(|p, events, _| {
        resolve::subtokenize(p, events);
    });
    own
};

struct Contents {
    id: TokenizerId,
    ok: State,
    previous: Cell<TokenId>,
}

impl Contents {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) {
            return p.crash("expected no eof or eol");
        }
        p.enter(self.id, "content");
        self.previous
            .set(p.enter_chunk(self.id, "chunkContent", Content::Content));
        self.data(p, code)
    }

    fn data(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF {
            return self.end(p, code);
        }
        if line_ending(code) {
            return p.check_for(self.id, &CONTINUATION, state!(self.go_on), state!(self.end))(
                p, code,
            );
        }
        p.consume(self.id, code);
        go(state!(self.data))
    }

    fn end(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.id, "chunkContent");
        p.exit(self.id, "content");
        (self.ok)(p, code)
    }

    fn go_on(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.consume(self.id, code);
        p.exit(self.id, "chunkContent");
        let previous = self.previous.get();
        let fields = Token {
            content: Some(Content::Content),
            previous: Some(previous),
            ..Token::default()
        };
        let token = p.enter_with(self.id, "chunkContent", fields);
        p.change(previous, |previous| previous.next = Some(token));
        self.previous.set(token);
        go(state!(self.data))
    }
}

/// Does a paragraph go on in the next line?
static CONTINUATION: Construct = Construct::partial(|_, context, ok, nok| {
    let id = context.id;
    State::new(move |p, code| {
        p.exit(id, "chunkContent");
        p.mark(id, "lineEnding", code);
        let (ok, nok) = (ok.clone(), nok.clone());
        go(spaces(
            id,
            State::new(move |p, code| {
                if ends(code) {
                    return nok(p, code);
                }
                p.interrupt_any(id, flow, nok.clone(), ok.clone())(p, code)
            }),
            "linePrefix",
            None,
        ))
    })
});

pub static QUOTE: Construct = {
    let mut own = Construct::new(quote);
    own.continuation = Some(&QUOTE_CONTINUATION);
    own.exit = Some(|p, id| {
        p.exit(id, "blockQuote");
    });
    own
};

static QUOTE_CONTINUATION: Construct = Construct::new(|p, context, ok, nok| {
    spaces(
        context.id,
        p.attempt(context.id, &QUOTE, ok, nok),
        "linePrefix",
        None,
    )
});

fn quote(_: &Parser, context: Context, ok: State, nok: State) -> State {
    let id = context.id;
    let after: State = State::new(move |p, code| {
        if space(code) {
            p.mark(id, "blockQuotePrefixWhitespace", code);
            p.exit(id, "blockQuotePrefix");
            return go(ok.clone());
        }
        p.exit(id, "blockQuotePrefix");
        ok(p, code)
    });
    State::new(move |p, code| {
        if !is(code, '>') {
            return nok(p, code);
        }
        if !p.container(id).borrow().open {
            p.enter_with(
                id,
                "blockQuote",
                Token {
                    container: true,
                    ..Token::default()
                },
            );
            p.container(id).borrow_mut().open = true;
        }
        p.enter(id, "blockQuotePrefix");
        p.mark(id, "blockQuoteMarker", code);
        go(after.clone())
    })
}

pub static LIST: Construct = {
    let mut own = Construct::new(|p, context, ok, nok| {
        let first = p.width_of_last(context.id, "linePrefix").unwrap_or(0);
        let own = Rc::new(List {
            context,
            ok,
            nok,
            first: Cell::new(first),
            size: Cell::new(0),
        });
        state!(own.start)
    });
    own.continuation = Some(&LIST_CONTINUATION);
    own.exit = Some(|p, id| {
        let kind = p.container(id).borrow().kind.unwrap_or("");
        p.exit(id, kind);
    });
    own
};

struct List {
    context: Context,
    ok: State,
    nok: State,
    first: Cell<i32>,
    size: Cell<i32>,
}

impl List {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        let bullet = is(code, '*') || is(code, '+') || is(code, '-');
        let container = p.container(id);
        let (had, marker) = (container.borrow().kind, container.borrow().marker);
        let kind = had.unwrap_or(if bullet {
            "listUnordered"
        } else {
            "listOrdered"
        });
        let unordered = kind == "listUnordered";
        if if unordered {
            marker.is_none_or(|marker| code == marker)
        } else {
            digit(code)
        } {
            if had.is_none() {
                container.borrow_mut().kind = Some(kind);
                p.enter_with(
                    id,
                    kind,
                    Token {
                        container: true,
                        ..Token::default()
                    },
                );
            }
            if unordered {
                p.enter(id, "listItemPrefix");
                return if is(code, '*') || is(code, '-') {
                    p.check_for(id, &BREAK, self.nok.clone(), state!(self.at_marker))(p, code)
                } else {
                    self.at_marker(p, code)
                };
            }
            if !p.interrupts(self.context) || is(code, '1') {
                p.enter(id, "listItemPrefix");
                p.enter(id, "listItemValue");
                return self.inside(p, code);
            }
        }
        (self.nok)(p, code)
    }

    fn inside(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        if digit(code) {
            self.size.set(self.size.get() + 1);
            if self.size.get() < 10 {
                p.consume(id, code);
                return go(state!(self.inside));
            }
        }
        let marker = p.container(id).borrow().marker;
        if (!p.interrupts(self.context) || self.size.get() < 2)
            && marker.map_or(is(code, ')') || is(code, '.'), |marker| code == marker)
        {
            p.exit(id, "listItemValue");
            return self.at_marker(p, code);
        }
        (self.nok)(p, code)
    }

    fn at_marker(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        if code == EOF {
            return p.crash("eof (`null`) is not a marker");
        }
        p.mark(id, "listItemMarker", code);
        p.container(id).borrow_mut().marker.get_or_insert(code);
        let blank = if p.interrupts(self.context) {
            self.nok.clone()
        } else {
            state!(self.on_blank)
        };
        let other = p.attempt(
            id,
            &LIST_BLANKS,
            state!(self.end_of_prefix),
            state!(self.other_prefix),
        );
        go(p.check_for(id, &BLANK_LINE, blank, other))
    }

    fn on_blank(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.container(self.context.id).borrow_mut().initial_blank_line = Some(true);
        self.first.set(self.first.get() + 1);
        self.end_of_prefix(p, code)
    }

    fn other_prefix(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if space(code) {
            p.mark(self.context.id, "listItemPrefixWhitespace", code);
            return go(state!(self.end_of_prefix));
        }
        (self.nok)(p, code)
    }

    fn end_of_prefix(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        let prefix = p.exit(id, "listItemPrefix");
        let size = self.first.get() + p.slice(id, prefix, true).len() as i32;
        p.container(id).borrow_mut().size = Some(size);
        (self.ok)(p, code)
    }
}

/// The blanks behind a list's sign. Without a limit, because guides have no code by indenting.
static LIST_BLANKS: Construct = Construct::partial(|_, context, ok, nok| {
    let id = context.id;
    let after: State = State::new(move |p, code| {
        let blanks = p
            .last_event(id)
            .is_some_and(|last| p.kind(last.token) == "listItemPrefixWhitespace");
        if !space(code) && blanks {
            ok(p, code)
        } else {
            nok(p, code)
        }
    });
    spaces(id, after, "listItemPrefixWhitespace", None)
});

static LIST_CONTINUATION: Construct = Construct::new(|p, context, ok, nok| {
    let id = context.id;
    p.container(id).borrow_mut().close_flow = false;
    let blank: State = {
        let ok = ok.clone();
        State::new(move |p, code| {
            let container = p.container(id);
            let mut own = container.borrow_mut();
            let first = own.initial_blank_line.unwrap_or(false);
            own.further_blank_lines.get_or_insert(first);
            let size = own.size.unwrap_or(0);
            drop(own);
            spaces(id, ok.clone(), "listItemIndent", Some(size + 1))(p, code)
        })
    };
    let other: State = {
        let ok = ok.clone();
        State::new(move |p, code| {
            let container = p.container(id);
            container.borrow_mut().close_flow = true;
            p.of(id).interrupt.set(false);
            spaces(
                id,
                p.attempt(id, &LIST, ok.clone(), nok.clone()),
                "linePrefix",
                None,
            )(p, code)
        })
    };
    let not_blank: State = State::new(move |p, code| {
        let container = p.container(id);
        let further = container.borrow().further_blank_lines.unwrap_or(false);
        container.borrow_mut().further_blank_lines = None;
        container.borrow_mut().initial_blank_line = None;
        if further || !space(code) {
            return other(p, code);
        }
        p.attempt(id, &LIST_INDENT, ok.clone(), other.clone())(p, code)
    });
    p.check_for(id, &BLANK_LINE, blank, not_blank)
});

/// As many blanks as the item began with.
static LIST_INDENT: Construct = Construct::partial(|p, context, ok, nok| {
    let id = context.id;
    let size = p.container(id).borrow().size.unwrap_or(0);
    let after: State = State::new(move |p, code| {
        let size = p.container(id).borrow().size.unwrap_or(0);
        if p.width_of_last(id, "listItemIndent") == Some(size) {
            ok(p, code)
        } else {
            nok(p, code)
        }
    });
    spaces(id, after, "listItemIndent", Some(size + 1))
});

pub static HEADING: Construct = {
    let mut own = Construct::new(|_, context, ok, nok| {
        let own = Rc::new(Heading {
            context,
            ok,
            nok,
            size: Cell::new(0),
        });
        state!(own.start)
    });
    own.resolve = Some(resolve::heading);
    own
};

struct Heading {
    context: Context,
    ok: State,
    nok: State,
    size: Cell<i32>,
}

impl Heading {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.context.id, "atxHeading");
        p.enter(self.context.id, "atxHeadingSequence");
        self.fence(p, code)
    }

    fn fence(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '#') {
            let size = self.size.get();
            self.size.set(size + 1);
            if size < 6 {
                p.consume(self.context.id, code);
                return go(state!(self.fence));
            }
        }
        if code == EOF || line_ending_or_space(code) {
            p.exit(self.context.id, "atxHeadingSequence");
            return if p.interrupts(self.context) {
                (self.ok)(p, code)
            } else {
                self.at_break(p, code)
            };
        }
        (self.nok)(p, code)
    }

    fn at_break(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        if is(code, '#') {
            p.enter(id, "atxHeadingSequence");
            return self.sequence(p, code);
        }
        if ends(code) {
            p.exit(id, "atxHeading");
            return (self.ok)(p, code);
        }
        if space(code) {
            return spaces(id, state!(self.at_break), "whitespace", None)(p, code);
        }
        p.enter(id, "atxHeadingText");
        self.data(p, code)
    }

    fn sequence(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '#') {
            p.consume(self.context.id, code);
            return go(state!(self.sequence));
        }
        p.exit(self.context.id, "atxHeadingSequence");
        self.at_break(p, code)
    }

    fn data(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF || is(code, '#') || line_ending_or_space(code) {
            p.exit(self.context.id, "atxHeadingText");
            return self.at_break(p, code);
        }
        p.consume(self.context.id, code);
        go(state!(self.data))
    }
}

/// A line across the page.
pub static BREAK: Construct = Construct::new(|_, context, ok, nok| {
    let id = context.id;
    State::new(move |p, code| {
        p.enter(id, "thematicBreak");
        let own = Rc::new(Break {
            id,
            ok: ok.clone(),
            nok: nok.clone(),
            marker: code,
            size: Cell::new(0),
        });
        own.at_break(p, code)
    })
});

struct Break {
    id: TokenizerId,
    ok: State,
    nok: State,
    marker: Code,
    size: Cell<i32>,
}

impl Break {
    fn at_break(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == self.marker {
            p.enter(self.id, "thematicBreakSequence");
            return self.sequence(p, code);
        }
        if space(code) {
            return spaces(self.id, state!(self.at_break), "whitespace", None)(p, code);
        }
        if self.size.get() < 3 || !ends(code) {
            return (self.nok)(p, code);
        }
        p.exit(self.id, "thematicBreak");
        (self.ok)(p, code)
    }

    fn sequence(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == self.marker {
            p.consume(self.id, code);
            self.size.set(self.size.get() + 1);
            return go(state!(self.sequence));
        }
        p.exit(self.id, "thematicBreakSequence");
        self.at_break(p, code)
    }
}

/// `===` or `---` under a line makes it a heading.
pub static UNDERLINE: Construct = {
    let mut own = Construct::new(underline);
    own.resolve_to = Some(resolve::underline);
    own
};

fn underline(p: &Parser, context: Context, ok: State, nok: State) -> State {
    fn sequence(id: TokenizerId, marker: Code, ok: State, nok: State) -> State {
        State::new(move |p, code| {
            if code == marker {
                p.consume(id, code);
                return go(sequence(id, marker, ok.clone(), nok.clone()));
            }
            p.exit(id, "setextHeadingLineSequence");
            let done: State = {
                let ok = ok.clone();
                State::new(move |p, code| {
                    p.exit(id, "setextHeadingLine");
                    ok(p, code)
                })
            };
            spaces(id, at_end(done, nok.clone()), "lineSuffix", None)(p, code)
        })
    }
    let id = context.id;
    let paragraph = {
        let own = p.of(id);
        let events = own.events.borrow();
        let last = events.iter().rev().map(|event| p.kind(event.token));
        last.into_iter()
            .find(|kind| !matches!(*kind, "lineEnding" | "linePrefix" | "content"))
            == Some("paragraph")
    };
    State::new(move |p, code| {
        if p.on_lazy_line(id) || !(p.interrupts(context) || paragraph) {
            return nok(p, code);
        }
        p.enter(id, "setextHeadingLine");
        p.enter(id, "setextHeadingLineSequence");
        sequence(id, code, ok.clone(), nok.clone())(p, code)
    })
}

/// Code between lines of ``` or ~~~.
pub static FENCED: Construct = {
    let mut own = Construct::new(|p, context, ok, nok| {
        let prefix = p.width_of_last(context.id, "linePrefix").unwrap_or(0);
        let own = Rc::new(Fenced {
            context,
            ok,
            nok,
            prefix,
            size: Cell::new(0),
            marker: Cell::new(0),
        });
        state!(own.start)
    });
    own.concrete = true;
    own
};

struct Fenced {
    context: Context,
    ok: State,
    nok: State,
    prefix: i32,
    size: Cell<i32>,
    marker: Cell<Code>,
}

impl Fenced {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        p.enter(id, "codeFenced");
        p.enter(id, "codeFencedFence");
        p.enter(id, "codeFencedFenceSequence");
        self.marker.set(code);
        self.sequence(p, code)
    }

    fn sequence(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == self.marker.get() {
            p.consume(self.context.id, code);
            self.size.set(self.size.get() + 1);
            return go(state!(self.sequence));
        }
        p.exit(self.context.id, "codeFencedFenceSequence");
        if self.size.get() < 3 {
            return (self.nok)(p, code);
        }
        spaces(self.context.id, state!(self.info_open), "whitespace", None)(p, code)
    }

    fn info_open(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) {
            return self.open_after(p, code);
        }
        p.enter(self.context.id, "codeFencedFenceInfo");
        p.enter_chunk(self.context.id, "chunkString", Content::String);
        self.info(p, code)
    }

    fn info(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        if code == EOF || line_ending_or_space(code) {
            p.exit(id, "chunkString");
            p.exit(id, "codeFencedFenceInfo");
            return spaces(id, state!(self.info_after), "whitespace", None)(p, code);
        }
        if is(code, '`') && code == self.marker.get() {
            return (self.nok)(p, code);
        }
        p.consume(id, code);
        go(state!(self.info))
    }

    fn info_after(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) {
            return self.open_after(p, code);
        }
        p.enter(self.context.id, "codeFencedFenceMeta");
        p.enter_chunk(self.context.id, "chunkString", Content::String);
        self.meta(p, code)
    }

    fn meta(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        if ends(code) {
            p.exit(id, "chunkString");
            p.exit(id, "codeFencedFenceMeta");
            return self.open_after(p, code);
        }
        if is(code, '`') && code == self.marker.get() {
            return (self.nok)(p, code);
        }
        p.consume(id, code);
        go(state!(self.meta))
    }

    fn open_after(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.context.id, "codeFencedFence");
        if p.interrupts(self.context) {
            (self.ok)(p, code)
        } else {
            self.content_start(p, code)
        }
    }

    fn content_start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        if code == EOF {
            return self.after(p, code);
        }
        if line_ending(code) {
            let content = if self.prefix != 0 {
                spaces(
                    id,
                    state!(self.content_start),
                    "linePrefix",
                    Some(self.prefix + 1),
                )
            } else {
                state!(self.content_start)
            };
            let own = self.clone();
            let closing =
                move |_: &Parser, context: Context, ok, nok| own.closing(context.id, ok, nok);
            let closes = p.attempt_own(id, closing, state!(self.after), content);
            return p.attempt(id, &NON_LAZY_LINE, closes, state!(self.after))(p, code);
        }
        p.enter(id, "codeFlowValue");
        self.content(p, code)
    }

    fn content(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) {
            p.exit(self.context.id, "codeFlowValue");
            return self.content_start(p, code);
        }
        p.consume(self.context.id, code);
        go(state!(self.content))
    }

    fn after(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.context.id, "codeFenced");
        (self.ok)(p, code)
    }

    /// The last line, with at least as many signs as the first.
    fn closing(&self, id: TokenizerId, ok: State, nok: State) -> State {
        fn sequence(id: TokenizerId, marker: Code, left: i32, ok: State, nok: State) -> State {
            State::new(move |p, code| {
                if code == marker {
                    p.consume(id, code);
                    return go(sequence(id, marker, left - 1, ok.clone(), nok.clone()));
                }
                if left > 0 {
                    return nok(p, code);
                }
                p.exit(id, "codeFencedFenceSequence");
                let ok = ok.clone();
                let done: State = State::new(move |p, code| {
                    p.exit(id, "codeFencedFence");
                    ok(p, code)
                });
                spaces(id, at_end(done, nok.clone()), "whitespace", None)(p, code)
            })
        }
        let (marker, size) = (self.marker.get(), self.size.get());
        let start: State = State::new(move |p, code| {
            p.enter(id, "codeFencedFence");
            p.enter(id, "codeFencedFenceSequence");
            sequence(id, marker, size, ok.clone(), nok.clone())(p, code)
        });
        spaces(id, start, "linePrefix", None)
    }
}

/// `[name]: address "title"`
pub static DEFINITION: Construct = Construct::new(|_, context, ok, nok| {
    let own = Rc::new(Definition {
        id: context.id,
        ok,
        nok,
        name: RefCell::default(),
    });
    state!(own.start)
});

struct Definition {
    id: TokenizerId,
    ok: State,
    nok: State,
    name: RefCell<String>,
}

impl Definition {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.id, "definition");
        let kinds = [
            "definitionLabel",
            "definitionLabelMarker",
            "definitionLabelString",
        ];
        label(self.id, state!(self.label_after), self.nok.clone(), kinds)(p, code)
    }

    fn label_after(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        *self.name.borrow_mut() = name_in_last(p, self.id);
        if !is(code, ':') {
            return (self.nok)(p, code);
        }
        p.mark(self.id, "definitionMarker", code);
        let after = || spaces(self.id, state!(self.after), "whitespace", None);
        let kinds = [
            "definitionDestination",
            "definitionDestinationLiteral",
            "definitionDestinationLiteralMarker",
            "definitionDestinationRaw",
            "definitionDestinationString",
        ];
        let title = p.attempt(self.id, &DEFINITION_TITLE, after(), after());
        go(whitespace(
            self.id,
            destination(self.id, title, self.nok.clone(), kinds, i32::MAX),
        ))
    }

    fn after(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if !ends(code) {
            return (self.nok)(p, code);
        }
        p.exit(self.id, "definition");
        let name = self.name.borrow().clone();
        if !p.defined.borrow().contains(&name) {
            p.defined.borrow_mut().push(name);
        }
        (self.ok)(p, code)
    }
}

/// The name in the `[name]` that was just read.
fn name_in_last(p: &Parser, id: TokenizerId) -> String {
    let Some(last) = p.last_event(id) else {
        p.crash("nothing was read yet");
        return String::new();
    };
    let text = p.slice(id, last.token, false);
    normalized(
        text.get(1..text.len().saturating_sub(1))
            .unwrap_or_default(),
    )
}

fn opens_title(code: Code) -> bool {
    is(code, '"') || is(code, '\'') || is(code, '(')
}

static DEFINITION_TITLE: Construct = Construct::partial(|_, context, ok, nok| {
    let id = context.id;
    let before: State = {
        let nok = nok.clone();
        State::new(move |p, code| {
            if !opens_title(code) {
                return nok(p, code);
            }
            let after = spaces(id, at_end(ok.clone(), nok.clone()), "whitespace", None);
            let kinds = [
                "definitionTitle",
                "definitionTitleMarker",
                "definitionTitleString",
            ];
            title(id, after, nok.clone(), kinds)(p, code)
        })
    };
    State::new(move |p, code| {
        if line_ending_or_space(code) {
            whitespace(id, before.clone())(p, code)
        } else {
            nok(p, code)
        }
    })
});

/// What stands between lines of `---` at the very top of a page.
pub static FRONT_MATTER: Construct = {
    let mut own = Construct::new(|_, context, ok, nok| {
        let own = Rc::new(FrontMatter {
            id: context.id,
            ok,
            nok,
        });
        state!(own.start)
    });
    own.concrete = true;
    own
};

struct FrontMatter {
    id: TokenizerId,
    ok: State,
    nok: State,
}

impl FrontMatter {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let now = p.now(self.id);
        if now.column != 1 || now.line != 1 {
            return (self.nok)(p, code);
        }
        p.enter(self.id, "yaml");
        p.attempt(self.id, &FENCE, state!(self.line_end), self.nok.clone())(p, code)
    }

    fn line_start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) {
            return self.line_end(p, code);
        }
        p.enter(self.id, "yamlValue");
        self.data(p, code)
    }

    fn data(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) {
            p.exit(self.id, "yamlValue");
            return self.line_end(p, code);
        }
        p.consume(self.id, code);
        go(state!(self.data))
    }

    fn line_end(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF {
            return (self.nok)(p, code);
        }
        p.mark(self.id, "lineEnding", code);
        go(p.attempt(self.id, &FENCE, state!(self.after), state!(self.line_start)))
    }

    fn after(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.id, "yaml");
        (self.ok)(p, code)
    }
}

/// `---`
static FENCE: Construct = Construct::partial(|_, context, ok, nok| {
    fn sequence(id: TokenizerId, left: i32, ok: State, nok: State) -> State {
        State::new(move |p, code| {
            if left == 0 {
                p.exit(id, "yamlFenceSequence");
                let ok = ok.clone();
                let done: State = State::new(move |p, code| {
                    p.exit(id, "yamlFence");
                    ok(p, code)
                });
                return spaces(id, at_end(done, nok.clone()), "whitespace", None)(p, code);
            }
            if is(code, '-') {
                p.consume(id, code);
                return go(sequence(id, left - 1, ok.clone(), nok.clone()));
            }
            nok(p, code)
        })
    }
    let id = context.id;
    State::new(move |p, code| {
        if !is(code, '-') {
            return nok(p, code);
        }
        p.enter(id, "yamlFence");
        p.enter(id, "yamlFenceSequence");
        sequence(id, 3, ok.clone(), nok.clone())(p, code)
    })
});

// In a line

static LINE_ENDING: Construct = Construct::new(|_, context, ok, _| {
    let id = context.id;
    State::new(move |p, code| {
        p.mark(id, "lineEnding", code);
        go(spaces(id, ok.clone(), "linePrefix", None))
    })
});

/// `\*`
static ESCAPE: Construct = Construct::new(|_, context, ok, nok| {
    let id = context.id;
    let open: State = State::new(move |p, code| {
        if !punctuation(code) {
            return nok(p, code);
        }
        p.mark(id, "characterEscapeValue", code);
        p.exit(id, "characterEscape");
        go(ok.clone())
    });
    State::new(move |p, code| {
        p.enter(id, "characterEscape");
        p.mark(id, "escapeMarker", code);
        go(open.clone())
    })
});

/// `\` at the end of a line.
static HARD_BREAK: Construct = Construct::new(|_, context, ok, nok| {
    let id = context.id;
    let open: State = State::new(move |p, code| {
        if !line_ending(code) {
            return nok(p, code);
        }
        p.exit(id, "hardBreakEscape");
        ok(p, code)
    });
    State::new(move |p, code| {
        p.enter(id, "hardBreakEscape");
        p.consume(id, code);
        go(open.clone())
    })
});

/// `&amp;`, `&#38;` or `&#x26;`
static REFERENCE: Construct = Construct::new(|_, context, ok, nok| {
    let own = Rc::new(Reference {
        id: context.id,
        ok,
        nok,
        size: Cell::new(0),
        max: Cell::new(31),
        kind: Cell::new(0),
    });
    state!(own.start)
});

struct Reference {
    id: TokenizerId,
    ok: State,
    nok: State,
    size: Cell<i32>,
    max: Cell<i32>,
    /// 0 for a name, or in which base the number is.
    kind: Cell<u8>,
}

impl Reference {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.id, "characterReference");
        p.mark(self.id, "characterReferenceMarker", code);
        go(state!(self.open))
    }

    fn open(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '#') {
            p.mark(self.id, "characterReferenceMarkerNumeric", code);
            return go(state!(self.numeric));
        }
        p.enter(self.id, "characterReferenceValue");
        self.value(p, code)
    }

    fn numeric(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, 'x') || is(code, 'X') {
            p.mark(self.id, "characterReferenceMarkerHexadecimal", code);
            p.enter(self.id, "characterReferenceValue");
            self.max.set(6);
            self.kind.set(16);
            return go(state!(self.value));
        }
        p.enter(self.id, "characterReferenceValue");
        self.max.set(7);
        self.kind.set(10);
        self.value(p, code)
    }

    fn value(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, ';') && self.size.get() != 0 {
            let token = p.exit(self.id, "characterReferenceValue");
            if self.kind.get() == 0
                && tables::entity(&string_of(&p.slice(self.id, token, false))).is_none()
            {
                return (self.nok)(p, code);
            }
            p.mark(self.id, "characterReferenceMarker", code);
            p.exit(self.id, "characterReference");
            return go(self.ok.clone());
        }
        let fits = match self.kind.get() {
            0 => alphanumeric(code),
            10 => digit(code),
            _ => hex_digit(code),
        };
        if fits {
            let size = self.size.get();
            self.size.set(size + 1);
            if size < self.max.get() {
                p.consume(self.id, code);
                return go(state!(self.value));
            }
        }
        (self.nok)(p, code)
    }
}

/// `code`
static CODE_TEXT: Construct = {
    let mut own = Construct::new(|_, context, ok, nok| {
        let own = Rc::new(CodeText {
            id: context.id,
            ok,
            nok,
            open: Cell::new(0),
            size: Cell::new(0),
            token: Cell::new(0),
        });
        state!(own.start)
    });
    own.resolve = Some(resolve::code_text);
    own.previous = Some(|p, id, code| {
        !is(code, '`')
            || p.last_event(id)
                .is_some_and(|last| p.kind(last.token) == "characterEscape")
    });
    own
};

struct CodeText {
    id: TokenizerId,
    ok: State,
    nok: State,
    open: Cell<i32>,
    size: Cell<i32>,
    token: Cell<TokenId>,
}

impl CodeText {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if CODE_TEXT
            .previous
            .is_some_and(|previous| !previous(p, self.id, p.previous(self.id)))
        {
            return p.crash("expected correct previous");
        }
        p.enter(self.id, "codeText");
        p.enter(self.id, "codeTextSequence");
        self.sequence_open(p, code)
    }

    fn sequence_open(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '`') {
            p.consume(self.id, code);
            self.open.set(self.open.get() + 1);
            return go(state!(self.sequence_open));
        }
        p.exit(self.id, "codeTextSequence");
        self.between(p, code)
    }

    fn between(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF {
            return (self.nok)(p, code);
        }
        if is(code, '`') {
            self.token.set(p.enter(self.id, "codeTextSequence"));
            self.size.set(0);
            return self.sequence_close(p, code);
        }
        if code == SPACE || line_ending(code) {
            p.mark(
                self.id,
                if code == SPACE { "space" } else { "lineEnding" },
                code,
            );
            return go(state!(self.between));
        }
        p.enter(self.id, "codeTextData");
        self.data(p, code)
    }

    fn data(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) || code == SPACE || is(code, '`') {
            p.exit(self.id, "codeTextData");
            return self.between(p, code);
        }
        p.consume(self.id, code);
        go(state!(self.data))
    }

    fn sequence_close(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '`') {
            p.consume(self.id, code);
            self.size.set(self.size.get() + 1);
            return go(state!(self.sequence_close));
        }
        if self.size.get() == self.open.get() {
            p.exit(self.id, "codeTextSequence");
            p.exit(self.id, "codeText");
            return (self.ok)(p, code);
        }
        p.change(self.token.get(), |token| token.kind = "codeTextData");
        self.data(p, code)
    }
}

/// `*` and `_`
static ATTENTION: Construct = {
    let mut own = Construct::new(|p, context, ok, _| {
        let id = context.id;
        let previous = p.previous(id);
        State::new(move |p, code| {
            p.enter(id, "attentionSequence");
            attention(id, previous, code, ok.clone())(p, code)
        })
    });
    own.resolve_all = Some(Resolver::Attention);
    own
};

fn attention(id: TokenizerId, previous: Code, marker: Code, ok: State) -> State {
    State::new(move |p, code| {
        if code == marker {
            p.consume(id, code);
            return go(attention(id, previous, marker, ok.clone()));
        }
        let token = p.exit(id, "attentionSequence");
        let (before, after) = (group(previous), group(code));
        let open = after == 0 || (after == 2 && before != 0) || attention_marker(code);
        let close = before == 0 || (before == 2 && after != 0) || attention_marker(previous);
        let star = is(marker, '*');
        p.change(token, |token| {
            token.open = if star {
                open
            } else {
                open && (before != 0 || !close)
            };
            token.close = if star {
                close
            } else {
                close && (after != 0 || !open)
            };
        });
        ok(p, code)
    })
}

/// `~`
static STRIKETHROUGH: Construct = {
    let mut own = Construct::new(|p, context, ok, nok| {
        let id = context.id;
        let previous = p.previous(id);
        State::new(move |p, code| {
            let escaped = p
                .last_event(id)
                .is_some_and(|last| p.kind(last.token) == "characterEscape");
            if is(previous, '~') && !escaped {
                return nok(p, code);
            }
            p.enter(id, "strikethroughSequenceTemporary");
            strikethrough(id, previous, 0, ok.clone(), nok.clone())(p, code)
        })
    });
    own.resolve_all = Some(Resolver::Strikethrough);
    own
};

fn strikethrough(id: TokenizerId, previous: Code, size: i32, ok: State, nok: State) -> State {
    State::new(move |p, code| {
        if is(code, '~') {
            if size > 1 {
                return nok(p, code);
            }
            p.consume(id, code);
            return go(strikethrough(
                id,
                previous,
                size + 1,
                ok.clone(),
                nok.clone(),
            ));
        }
        let token = p.exit(id, "strikethroughSequenceTemporary");
        let (before, after) = (group(previous), group(code));
        p.change(token, |token| {
            token.open = after == 0 || (after == 2 && before != 0);
            token.close = before == 0 || (before == 2 && after != 0);
        });
        ok(p, code)
    })
}

/// `![`
static LABEL_START_IMAGE: Construct = {
    let mut own = Construct::new(|_, context, ok, nok| {
        let id = context.id;
        let open: State = State::new(move |p, code| {
            if !is(code, '[') {
                return nok(p, code);
            }
            p.mark(id, "labelMarker", code);
            p.exit(id, "labelImage");
            go(ok.clone())
        });
        State::new(move |p, code| {
            p.enter(id, "labelImage");
            p.mark(id, "labelImageMarker", code);
            go(open.clone())
        })
    });
    own.resolve_all = Some(Resolver::Labels);
    own
};

/// `[`
static LABEL_START_LINK: Construct = {
    let mut own = Construct::new(|_, context, ok, _| {
        let id = context.id;
        State::new(move |p, code| {
            p.enter(id, "labelLink");
            p.mark(id, "labelMarker", code);
            p.exit(id, "labelLink");
            go(ok.clone())
        })
    });
    own.resolve_all = Some(Resolver::Labels);
    own
};

/// `]`, with the address or name behind it.
static LABEL_END: Construct = {
    let mut own = Construct::new(|p, context, ok, nok| {
        let own = p.of(context.id);
        let start = own
            .events
            .borrow()
            .iter()
            .rev()
            .map(|event| event.token)
            .find(|token| {
                p.look(*token, |token| {
                    matches!(token.kind, "labelImage" | "labelLink") && !token.balanced
                })
            });
        let own = Rc::new(LabelEnd {
            id: context.id,
            ok,
            nok,
            start,
            defined: Cell::new(false),
        });
        state!(own.start)
    });
    own.resolve_to = Some(resolve::label_end);
    own.resolve_all = Some(Resolver::Labels);
    own
};

struct LabelEnd {
    id: TokenizerId,
    ok: State,
    nok: State,
    start: Option<TokenId>,
    defined: Cell<bool>,
}

impl LabelEnd {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let Some(start) = self.start else {
            return (self.nok)(p, code);
        };
        if p.look(start, |start| start.inactive) {
            return self.balanced(p, code);
        }
        let name = normalized(&p.slice_between(self.id, p.end(start), p.now(self.id)));
        self.defined.set(p.defined.borrow().contains(&name));
        p.enter(self.id, "labelEnd");
        p.mark(self.id, "labelMarker", code);
        p.exit(self.id, "labelEnd");
        go(state!(self.after))
    }

    fn after(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let ok = self.ok.clone();
        let defined = self.defined.get();
        if is(code, '(') {
            let other = if defined {
                ok.clone()
            } else {
                state!(self.balanced)
            };
            return p.attempt(self.id, &RESOURCE, ok, other)(p, code);
        }
        if is(code, '[') {
            let mut other = state!(self.balanced);
            if defined {
                other = p.attempt(self.id, &COLLAPSED_REFERENCE, ok.clone(), other);
            }
            return p.attempt(self.id, &FULL_REFERENCE, ok, other)(p, code);
        }
        if defined {
            ok(p, code)
        } else {
            self.balanced(p, code)
        }
    }

    fn balanced(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if let Some(start) = self.start {
            p.change(start, |start| start.balanced = true);
        }
        (self.nok)(p, code)
    }
}

/// `(address "title")`
static RESOURCE: Construct = Construct::new(|_, context, ok, nok| {
    let own = Rc::new(Resource {
        id: context.id,
        ok,
        nok,
    });
    state!(own.start)
});

struct Resource {
    id: TokenizerId,
    ok: State,
    nok: State,
}

impl Resource {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.id, "resource");
        p.mark(self.id, "resourceMarker", code);
        go(whitespace(self.id, state!(self.open)))
    }

    fn open(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, ')') {
            return self.end(p, code);
        }
        let kinds = [
            "resourceDestination",
            "resourceDestinationLiteral",
            "resourceDestinationLiteralMarker",
            "resourceDestinationRaw",
            "resourceDestinationString",
        ];
        destination(
            self.id,
            state!(self.destination_after),
            self.nok.clone(),
            kinds,
            32,
        )(p, code)
    }

    fn destination_after(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if line_ending_or_space(code) {
            return whitespace(self.id, state!(self.between))(p, code);
        }
        self.end(p, code)
    }

    fn between(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if opens_title(code) {
            let kinds = [
                "resourceTitle",
                "resourceTitleMarker",
                "resourceTitleString",
            ];
            return title(
                self.id,
                whitespace(self.id, state!(self.end)),
                self.nok.clone(),
                kinds,
            )(p, code);
        }
        self.end(p, code)
    }

    fn end(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if !is(code, ')') {
            return (self.nok)(p, code);
        }
        p.mark(self.id, "resourceMarker", code);
        p.exit(self.id, "resource");
        go(self.ok.clone())
    }
}

/// `[name]` behind a label
static FULL_REFERENCE: Construct = Construct::new(|_, context, ok, nok| {
    let id = context.id;
    let after: State = {
        let nok = nok.clone();
        State::new(move |p, code| {
            let name = name_in_last(p, id);
            let defined = p.defined.borrow().contains(&name);
            if defined { ok(p, code) } else { nok(p, code) }
        })
    };
    label(
        id,
        after,
        nok,
        ["reference", "referenceMarker", "referenceString"],
    )
});

/// `[]` behind a label
static COLLAPSED_REFERENCE: Construct = Construct::new(|_, context, ok, nok| {
    let id = context.id;
    let open: State = State::new(move |p, code| {
        if !is(code, ']') {
            return nok(p, code);
        }
        p.mark(id, "referenceMarker", code);
        p.exit(id, "reference");
        go(ok.clone())
    });
    State::new(move |p, code| {
        p.enter(id, "reference");
        p.mark(id, "referenceMarker", code);
        go(open.clone())
    })
});
