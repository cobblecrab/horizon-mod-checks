//! The part of micromark that every kind of Markdown runs on: a machine that is fed one character at a time and writes
//! down where each piece of the page begins and ends. A port of the original's `guideme.libs.micromark.Tokenizer`.
//!
//! Its shape follows the original closely on purpose, so that both read every page the same, also a wrongly written one.

use super::Point;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// One character of a page in Java's sense, or one of the signs below.
pub type Code = i32;
pub const CR: Code = -5;
pub const LF: Code = -4;
pub const CRLF: Code = -3;
pub const TAB: Code = -2;
pub const VIRTUAL_SPACE: Code = -1;
pub const EOF: Code = i32::MIN;
pub const SPACE: Code = 32;

/// What to do with the next character. `None` after the last one.
#[derive(Clone)]
pub struct State(Rc<Step>);
type Step = dyn Fn(&Parser, Code) -> Next;
pub type Next = Option<State>;

impl State {
    pub fn new(step: impl Fn(&Parser, Code) -> Next + 'static) -> Self {
        Self(Rc::new(step))
    }
}

impl std::ops::Deref for State {
    type Target = dyn Fn(&Parser, Code) -> Next;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

/// Turns one of a machine's own functions into a [`State`].
macro_rules! state {
    ($machine:ident . $function:ident) => {{
        let machine = $machine.clone();
        $crate::md::engine::State::new(move |p, code| machine.$function(p, code))
    }};
}
pub(crate) use state;

/// A place, with where it is in the pieces the tokenizer was fed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct At {
    pub line: i32,
    pub column: i32,
    pub offset: i32,
    pub index: i32,
    pub buffer: i32,
}

impl At {
    pub fn point(self) -> Point {
        Point {
            line: self.line as usize,
            column: self.column as usize,
            offset: self.offset as usize,
        }
    }

    pub fn moved(self, by: i32) -> At {
        At {
            column: self.column + by,
            offset: self.offset + by,
            buffer: self.buffer + by,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::enum_variant_names, reason = "the original's names")]
pub enum Content {
    Flow,
    Content,
    Text,
    String,
}

pub type TokenId = usize;
pub type TokenizerId = usize;

#[derive(Clone, Debug, Default)]
pub struct Token {
    pub kind: &'static str,
    pub start: At,
    /// `None` as long as the token is open.
    pub end: Option<At>,
    pub previous: Option<TokenId>,
    pub next: Option<TokenId>,
    pub content: Option<Content>,
    pub tokenizer: Option<TokenizerId>,
    pub open: bool,
    pub close: bool,
    pub container: bool,
    pub inactive: bool,
    pub balanced: bool,
    pub spread: bool,
    pub align: Vec<Option<super::Align>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub enter: bool,
    pub token: TokenId,
    /// The tokenizer that knows the text of the token.
    pub of: TokenizerId,
}

#[derive(Clone, Debug)]
pub enum Chunk {
    Text(Rc<[u16]>),
    Code(Code),
}

/// What a list or a quote remembers from line to line.
#[derive(Default)]
pub struct Container {
    pub kind: Option<&'static str>,
    pub marker: Option<Code>,
    pub close_flow: bool,
    pub initial_blank_line: Option<bool>,
    pub further_blank_lines: Option<bool>,
    pub size: Option<i32>,
    pub open: bool,
}

pub type Tokenize = fn(&Parser, Context, State, State) -> State;
type OwnTokenize = dyn Fn(&Parser, Context, State, State) -> State;
pub type Resolve = fn(&Parser, &mut Vec<Event>, TokenizerId);

/// What cleans up at the end of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolver {
    LineSuffixes,
    Attention,
    Labels,
    Strikethrough,
}

/// One kind of Markdown.
pub struct Construct {
    pub tokenize: Tokenize,
    pub partial: bool,
    pub concrete: bool,
    pub resolve: Option<Resolve>,
    pub resolve_to: Option<Resolve>,
    pub resolve_all: Option<Resolver>,
    pub previous: Option<fn(&Parser, TokenizerId, Code) -> bool>,
    pub continuation: Option<&'static Construct>,
    pub exit: Option<fn(&Parser, TokenizerId)>,
}

impl Construct {
    pub const fn new(tokenize: Tokenize) -> Self {
        Self {
            tokenize,
            partial: false,
            concrete: false,
            resolve: None,
            resolve_to: None,
            resolve_all: None,
            previous: None,
            continuation: None,
            exit: None,
        }
    }

    pub const fn partial(tokenize: Tokenize) -> Self {
        let mut own = Self::new(tokenize);
        own.partial = true;
        own
    }
}

/// A kind of Markdown that is always there, or one that only a certain piece of code knows how to end.
#[derive(Clone)]
pub enum Try {
    Known(&'static Construct),
    Own(Rc<OwnTokenize>),
}

impl Try {
    fn known(&self) -> Option<&'static Construct> {
        match self {
            Try::Known(construct) => Some(construct),
            Try::Own(_) => None,
        }
    }

    fn partial(&self) -> bool {
        self.known().is_none_or(|construct| construct.partial)
    }
}

/// Which tokenizer a machine works for, and whether it only looks whether something may interrupt what goes on.
#[derive(Clone, Copy)]
pub struct Context {
    pub id: TokenizerId,
    pub interrupted: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Keeps what was read when it fits.
    Attempt,
    /// Goes back in any case.
    Check,
    Interrupt,
}

#[derive(Clone)]
struct Saved {
    at: At,
    previous: Code,
    current: Option<&'static Construct>,
    events: usize,
    stack: Vec<TokenId>,
}

pub struct Tokenizer {
    at: Cell<At>,
    column_start: RefCell<HashMap<i32, i32>>,
    resolvers: RefCell<Vec<Resolver>>,
    chunks: RefCell<Vec<Chunk>>,
    stack: RefCell<Vec<TokenId>>,
    consumed: Cell<bool>,
    expected: Cell<Code>,
    state: RefCell<Next>,
    pub previous: Cell<Code>,
    pub interrupt: Cell<bool>,
    pub current: Cell<Option<&'static Construct>>,
    pub container: RefCell<Rc<RefCell<Container>>>,
    pub events: RefCell<Vec<Event>>,
    pub table_interrupts: Cell<bool>,
}

/// Why reading stopped. The original catches the first and shows it on the page; the second is a mistake of its own
/// that it doesn't expect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    Page { message: String, at: Option<Point> },
    Crash(String),
}

/// Everything that belongs to reading one page.
#[derive(Default)]
pub struct Parser {
    pub tokens: RefCell<Vec<Token>>,
    pub tokenizers: RefCell<Vec<Rc<Tokenizer>>>,
    /// The names that `[name]: address` gave a meaning.
    pub defined: RefCell<Vec<String>>,
    pub lazy: RefCell<HashMap<i32, bool>>,
    pub fail: RefCell<Option<Fail>>,
}

pub fn line_ending(code: Code) -> bool {
    code != EOF && code < TAB
}

pub fn space(code: Code) -> bool {
    matches!(code, TAB | VIRTUAL_SPACE | SPACE)
}

pub fn line_ending_or_space(code: Code) -> bool {
    code != EOF && (code < 0 || code == SPACE)
}

impl Parser {
    pub fn failed(&self) -> bool {
        self.fail.borrow().is_some()
    }

    /// Stops reading. Only the first reason counts.
    pub fn stop(&self, fail: Fail) -> Next {
        self.fail.borrow_mut().get_or_insert(fail);
        None
    }

    pub fn crash(&self, why: &str) -> Next {
        self.stop(Fail::Crash(why.to_owned()))
    }

    fn check(&self, fits: bool, why: &str) {
        if !fits {
            self.crash(why);
        }
    }

    pub fn of(&self, id: TokenizerId) -> Rc<Tokenizer> {
        self.tokenizers.borrow()[id].clone()
    }

    pub fn add(&self, token: Token) -> TokenId {
        let mut tokens = self.tokens.borrow_mut();
        tokens.push(token);
        tokens.len() - 1
    }

    pub fn kind(&self, token: TokenId) -> &'static str {
        self.tokens.borrow()[token].kind
    }

    pub fn change<T>(&self, token: TokenId, how: impl FnOnce(&mut Token) -> T) -> T {
        how(&mut self.tokens.borrow_mut()[token])
    }

    pub fn look<T>(&self, token: TokenId, how: impl FnOnce(&Token) -> T) -> T {
        how(&self.tokens.borrow()[token])
    }

    pub fn start(&self, token: TokenId) -> At {
        self.tokens.borrow()[token].start
    }

    /// Where a token ends. An open one has no end, which the original only asks by mistake.
    pub fn end(&self, token: TokenId) -> At {
        let end = self.tokens.borrow()[token].end;
        end.unwrap_or_else(|| {
            self.crash("the token is still open");
            At::default()
        })
    }

    pub fn create(&self, content: Option<Content>, from: Option<At>) -> TokenizerId {
        let id = {
            let mut all = self.tokenizers.borrow_mut();
            all.push(Rc::new(Tokenizer {
                at: Cell::new(match from {
                    Some(from) => At {
                        index: 0,
                        buffer: -1,
                        ..from
                    },
                    None => At {
                        line: 1,
                        column: 1,
                        offset: 0,
                        index: 0,
                        buffer: -1,
                    },
                }),
                column_start: RefCell::default(),
                resolvers: RefCell::new(match content {
                    Some(Content::Text) => vec![Resolver::LineSuffixes],
                    _ => Vec::new(),
                }),
                chunks: RefCell::default(),
                stack: RefCell::default(),
                consumed: Cell::new(true),
                expected: Cell::new(0),
                state: RefCell::new(None),
                previous: Cell::new(EOF),
                interrupt: Cell::new(false),
                current: Cell::new(None),
                container: RefCell::default(),
                events: RefCell::default(),
                table_interrupts: Cell::new(false),
            }));
            all.len() - 1
        };
        let state = super::starts::initial(self, content, id);
        *self.of(id).state.borrow_mut() = Some(state);
        id
    }

    pub fn now(&self, id: TokenizerId) -> At {
        self.of(id).at.get()
    }

    pub fn previous(&self, id: TokenizerId) -> Code {
        self.of(id).previous.get()
    }

    pub fn interrupts(&self, context: Context) -> bool {
        context.interrupted || self.of(context.id).interrupt.get()
    }

    pub fn on_lazy_line(&self, id: TokenizerId) -> bool {
        self.lazy_line(self.now(id).line)
    }

    pub fn lazy_line(&self, line: i32) -> bool {
        self.lazy.borrow().get(&line).copied().unwrap_or(false)
    }

    pub fn last_event(&self, id: TokenizerId) -> Option<Event> {
        self.of(id).events.borrow().last().copied()
    }

    /// How wide the blanks in front of what comes now are.
    pub fn width_of_last(&self, id: TokenizerId, kind: &str) -> Option<i32> {
        let last = self.last_event(id)?;
        (self.kind(last.token) == kind).then(|| self.slice(last.of, last.token, true).len() as i32)
    }

    pub fn container(&self, id: TokenizerId) -> Rc<RefCell<Container>> {
        self.of(id).container.borrow().clone()
    }

    pub fn consume(&self, id: TokenizerId, code: Code) {
        let own = self.of(id);
        self.check(
            code == own.expected.get(),
            "expected given code to equal expected code",
        );
        self.check(
            !own.consumed.get(),
            "expected code to not have been consumed",
        );
        let last = own.events.borrow().last().copied();
        if code == EOF {
            self.check(
                last.is_none_or(|last| !last.enter),
                "expected last token to be open",
            );
        } else {
            self.check(
                last.is_some_and(|last| last.enter),
                "expected last token to be open",
            );
        }
        if self.failed() {
            return;
        }
        let mut at = own.at.get();
        if line_ending(code) {
            at.line += 1;
            at.column = 1;
            at.offset += if code == CRLF { 2 } else { 1 };
            own.at.set(at);
            own.skip();
            at = own.at.get();
        } else if code != VIRTUAL_SPACE {
            at.column += 1;
            at.offset += 1;
        }
        if at.buffer < 0 {
            at.index += 1;
        } else {
            at.buffer += 1;
            if let Some(Chunk::Text(text)) = own.chunks.borrow().get(at.index as usize)
                && at.buffer as usize == text.len()
            {
                at.buffer = -1;
                at.index += 1;
            }
        }
        own.at.set(at);
        own.previous.set(code);
        own.consumed.set(true);
    }

    pub fn enter(&self, id: TokenizerId, kind: &'static str) -> TokenId {
        self.enter_with(id, kind, Token::default())
    }

    /// Begins a piece that is read again later, as `content`.
    pub fn enter_chunk(&self, id: TokenizerId, kind: &'static str, content: Content) -> TokenId {
        self.enter_with(
            id,
            kind,
            Token {
                content: Some(content),
                ..Token::default()
            },
        )
    }

    pub fn enter_with(&self, id: TokenizerId, kind: &'static str, fields: Token) -> TokenId {
        let own = self.of(id);
        let token = self.add(Token {
            kind,
            start: own.at.get(),
            ..fields
        });
        own.events.borrow_mut().push(Event {
            enter: true,
            token,
            of: id,
        });
        own.stack.borrow_mut().push(token);
        token
    }

    pub fn exit(&self, id: TokenizerId, kind: &'static str) -> TokenId {
        let own = self.of(id);
        let Some(token) = own.stack.borrow_mut().pop() else {
            self.crash("cannot close w/o open tokens");
            return self.add(Token {
                kind,
                start: own.at.get(),
                end: Some(own.at.get()),
                ..Token::default()
            });
        };
        let now = own.at.get();
        let (same, start) = self.change(token, |token| {
            token.end = Some(now);
            (token.kind == kind, token.start)
        });
        self.check(same, "expected exit token to match current token");
        self.check(
            !(start.index == now.index && start.buffer == now.buffer),
            "expected non-empty token",
        );
        own.events.borrow_mut().push(Event {
            enter: false,
            token,
            of: id,
        });
        token
    }

    /// `enter`, `consume` and `exit` for one character that is a piece by itself.
    pub fn mark(&self, id: TokenizerId, kind: &'static str, code: Code) {
        self.enter(id, kind);
        self.consume(id, code);
        self.exit(id, kind);
    }

    pub fn define_skip(&self, id: TokenizerId, at: At) {
        let own = self.of(id);
        own.column_start.borrow_mut().insert(at.line, at.column);
        own.skip();
    }

    /// Feeds a tokenizer. It answers when it got the end of the text.
    pub fn write(&self, id: TokenizerId, chunks: Vec<Chunk>) {
        let own = self.of(id);
        let ends = matches!(chunks.last(), Some(Chunk::Code(EOF)));
        own.chunks.borrow_mut().extend(chunks);
        self.main(&own);
        if !ends || self.failed() {
            return;
        }
        if own.events.borrow().last().is_some_and(|last| last.enter) {
            self.crash("expected last token to end");
            return;
        }
        let mut events = own.events.take();
        let resolvers = own.resolvers.borrow().clone();
        for resolver in resolvers {
            super::resolve::all(self, resolver, &mut events, id);
        }
        own.events.replace(events);
    }

    fn main(&self, own: &Tokenizer) {
        loop {
            let at = own.at.get();
            let chunk = own.chunks.borrow().get(at.index as usize).cloned();
            match chunk {
                None => return,
                Some(Chunk::Code(code)) => self.go(own, code),
                Some(Chunk::Text(text)) => {
                    if at.buffer < 0 {
                        own.at.set(At { buffer: 0, ..at });
                    }
                    if text.is_empty() {
                        // The original never gets out of here.
                        self.crash("an empty piece of text");
                    }
                    while !self.failed() && own.at.get().index == at.index {
                        let buffer = own.at.get().buffer;
                        if buffer < 0 || buffer as usize >= text.len() {
                            break;
                        }
                        self.go(own, text[buffer as usize].into());
                    }
                }
            }
            if self.failed() {
                return;
            }
        }
    }

    fn go(&self, own: &Tokenizer, code: Code) {
        self.check(own.consumed.get(), "expected character to be consumed");
        own.consumed.set(false);
        own.expected.set(code);
        let state = own.state.take();
        let Some(state) = state else {
            self.crash("expected state");
            return;
        };
        if self.failed() {
            return;
        }
        let next = state(self, code);
        *own.state.borrow_mut() = next;
    }

    fn save(&self, own: &Tokenizer) -> Saved {
        Saved {
            at: own.at.get(),
            previous: own.previous.get(),
            current: own.current.get(),
            events: own.events.borrow().len(),
            stack: own.stack.borrow().clone(),
        }
    }

    fn restore(&self, own: &Tokenizer, saved: &Saved) {
        own.at.set(saved.at);
        own.previous.set(saved.previous);
        own.current.set(saved.current);
        own.events.borrow_mut().truncate(saved.events);
        *own.stack.borrow_mut() = saved.stack.clone();
        own.skip();
    }

    fn keep(&self, own: &Tokenizer, id: TokenizerId, construct: &'static Construct, from: usize) {
        if let Some(resolver) = construct.resolve_all
            && !own.resolvers.borrow().contains(&resolver)
        {
            own.resolvers.borrow_mut().push(resolver);
        }
        if let Some(resolve) = construct.resolve {
            let mut events = own.events.borrow_mut().split_off(from);
            resolve(self, &mut events, id);
            own.events.borrow_mut().append(&mut events);
        }
        if let Some(resolve) = construct.resolve_to {
            let mut events = own.events.take();
            resolve(self, &mut events, id);
            own.events.replace(events);
        }
        if !construct.partial && own.events.borrow().last().is_some_and(|last| last.enter) {
            self.crash("expected last token to end");
        }
    }

    pub fn attempt(
        &self,
        id: TokenizerId,
        what: &'static Construct,
        ok: State,
        nok: State,
    ) -> State {
        hook(Way::Attempt, id, vec![Try::Known(what)], ok, nok)
    }

    pub fn check_for(
        &self,
        id: TokenizerId,
        what: &'static Construct,
        ok: State,
        nok: State,
    ) -> State {
        hook(Way::Check, id, vec![Try::Known(what)], ok, nok)
    }

    pub fn attempt_own(
        &self,
        id: TokenizerId,
        what: impl Fn(&Parser, Context, State, State) -> State + 'static,
        ok: State,
        nok: State,
    ) -> State {
        hook(Way::Attempt, id, vec![Try::Own(Rc::new(what))], ok, nok)
    }

    pub fn attempt_any(&self, id: TokenizerId, what: Table, ok: State, nok: State) -> State {
        any(Way::Attempt, id, what, ok, nok)
    }

    pub fn check_any(&self, id: TokenizerId, what: Table, ok: State, nok: State) -> State {
        any(Way::Check, id, what, ok, nok)
    }

    pub fn interrupt_any(&self, id: TokenizerId, what: Table, ok: State, nok: State) -> State {
        any(Way::Interrupt, id, what, ok, nok)
    }

    pub fn stream(&self, id: TokenizerId, start: At, end: At) -> Vec<Chunk> {
        let own = self.of(id);
        let chunks = own.chunks.borrow();
        let piece = |index: i32, from: i32, to: Option<i32>| -> Option<Chunk> {
            let Some(Chunk::Text(text)) = usize::try_from(index)
                .ok()
                .and_then(|index| chunks.get(index))
            else {
                return None;
            };
            let to = to.map_or(text.len(), |to| to as usize);
            text.get(from as usize..to)
                .map(|text| Chunk::Text(text.into()))
        };
        let wrong = || {
            self.crash("a piece of text that isn't there");
            Vec::new()
        };
        if start.index == end.index {
            if start.buffer < 0 || end.buffer < 0 {
                return wrong();
            }
            return match piece(start.index, start.buffer, Some(end.buffer)) {
                Some(chunk) => vec![chunk],
                None => wrong(),
            };
        }
        if start.index < 0 || end.index < start.index || end.index as usize > chunks.len() {
            return wrong();
        }
        let mut view = chunks[start.index as usize..end.index as usize].to_vec();
        if start.buffer > -1 {
            match piece(start.index, start.buffer, None) {
                Some(chunk) => view[0] = chunk,
                None => return wrong(),
            }
        }
        if end.buffer > 0 {
            match piece(end.index, 0, Some(end.buffer)) {
                Some(chunk) => view.push(chunk),
                None => return wrong(),
            }
        }
        view
    }

    pub fn stream_of(&self, id: TokenizerId, token: TokenId) -> Vec<Chunk> {
        let (start, end) = (self.start(token), self.end(token));
        if self.failed() {
            Vec::new()
        } else {
            self.stream(id, start, end)
        }
    }

    pub fn slice(&self, id: TokenizerId, token: TokenId, expand_tabs: bool) -> Vec<u16> {
        written(&self.stream_of(id, token), expand_tabs)
    }

    pub fn slice_between(&self, id: TokenizerId, start: At, end: At) -> Vec<u16> {
        written(&self.stream(id, start, end), false)
    }
}

/// Which kinds of Markdown can begin with a character.
pub type Table = fn(Code) -> &'static [&'static Construct];

fn any(way: Way, id: TokenizerId, what: Table, ok: State, nok: State) -> State {
    State::new(move |p, code| {
        let all = what(code)
            .iter()
            .map(|construct| Try::Known(construct))
            .collect();
        hook(way, id, all, ok.clone(), nok.clone())(p, code)
    })
}

struct Hook {
    way: Way,
    id: TokenizerId,
    tries: Vec<Try>,
    ok: State,
    nok: State,
}

fn hook(way: Way, id: TokenizerId, tries: Vec<Try>, ok: State, nok: State) -> State {
    if tries.is_empty() {
        return nok;
    }
    try_one(
        Rc::new(Hook {
            way,
            id,
            tries,
            ok,
            nok,
        }),
        0,
    )
}

fn try_one(hook: Rc<Hook>, index: usize) -> State {
    State::new(move |p, code| {
        let own = p.of(hook.id);
        let saved = Rc::new(p.save(&own));
        let what = &hook.tries[index];
        if !what.partial() {
            own.current.set(what.known());
        }
        let context = Context {
            id: hook.id,
            interrupted: hook.way == Way::Interrupt,
        };
        let ok: State = {
            let (hook, own, saved) = (hook.clone(), own.clone(), saved.clone());
            State::new(move |p, _| {
                own.consumed.set(true);
                match hook.way {
                    Way::Attempt => {
                        if let Some(construct) = hook.tries[index].known() {
                            p.keep(&own, hook.id, construct, saved.events);
                        }
                    }
                    Way::Check | Way::Interrupt => p.restore(&own, &saved),
                }
                Some(hook.ok.clone())
            })
        };
        let nok: State = {
            let hook = hook.clone();
            State::new(move |p, _| {
                own.consumed.set(true);
                p.restore(&own, &saved);
                Some(if index + 1 < hook.tries.len() {
                    try_one(hook.clone(), index + 1)
                } else {
                    hook.nok.clone()
                })
            })
        };
        let state = match what {
            Try::Known(construct) => (construct.tokenize)(p, context, ok, nok),
            Try::Own(tokenize) => tokenize(p, context, ok, nok),
        };
        state(p, code)
    })
}

impl Tokenizer {
    fn skip(&self) {
        let mut at = self.at.get();
        if at.column < 2
            && let Some(column) = self.column_start.borrow().get(&at.line)
        {
            at.column = *column;
            at.offset += column - 1;
            self.at.set(at);
        }
    }

    pub fn concrete(&self) -> bool {
        self.current
            .get()
            .is_some_and(|construct| construct.concrete)
    }
}

pub fn written(chunks: &[Chunk], expand_tabs: bool) -> Vec<u16> {
    let mut out = Vec::new();
    let mut at_tab = false;
    for chunk in chunks {
        match chunk {
            Chunk::Text(text) => out.extend_from_slice(text),
            Chunk::Code(CR) => out.push(13),
            Chunk::Code(LF) => out.push(10),
            Chunk::Code(CRLF) => out.extend([13, 10]),
            Chunk::Code(TAB) => out.push(if expand_tabs { 32 } else { 9 }),
            Chunk::Code(VIRTUAL_SPACE) => {
                if !expand_tabs && at_tab {
                    continue;
                }
                out.push(32);
            }
            Chunk::Code(code) => out.push(*code as u16),
        }
        at_tab = matches!(chunk, Chunk::Code(TAB));
    }
    out
}

pub fn string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// Splits a page in pieces of text with the signs for tabs and line ends in between.
pub fn chunks(text: &str) -> Vec<Chunk> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut from = usize::from(units.first() == Some(&0xfeff));
    let mut column = 1;
    let mut after_return = false;
    let mut out = Vec::new();
    while from < units.len() {
        let Some(at) = units[from..]
            .iter()
            .position(|unit| matches!(unit, 0 | 9 | 10 | 13))
            .map(|at| at + from)
        else {
            break;
        };
        if units[at] == 10 && from == at && after_return {
            out.push(Chunk::Code(CRLF));
            after_return = false;
        } else {
            if after_return {
                out.push(Chunk::Code(CR));
                after_return = false;
            }
            if from < at {
                out.push(Chunk::Text(units[from..at].into()));
                column += at - from;
            }
            match units[at] {
                0 => {
                    out.push(Chunk::Code(0xfffd));
                    column += 1;
                }
                9 => {
                    let next = column.div_ceil(4) * 4;
                    out.push(Chunk::Code(TAB));
                    while column < next {
                        out.push(Chunk::Code(VIRTUAL_SPACE));
                        column += 1;
                    }
                    column += 1;
                }
                10 => {
                    out.push(Chunk::Code(LF));
                    column = 1;
                }
                _ => {
                    after_return = true;
                    column = 1;
                }
            }
        }
        from = at + 1;
    }
    if after_return {
        out.push(Chunk::Code(CR));
    }
    if from < units.len() {
        out.push(Chunk::Text(units[from..].into()));
    }
    out.push(Chunk::Code(EOF));
    out
}
