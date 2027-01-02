//! How reading begins for a whole page, for the blocks on it, for the text in a block and for short strings.

use super::constructs as c;
use super::engine::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub fn initial(p: &Parser, content: Option<Content>, id: TokenizerId) -> State {
    match content {
        None => {
            let own = Rc::new(Document {
                id,
                stack: RefCell::default(),
                continued: Cell::new(0),
                flow: Cell::new(None),
                token: Cell::new(None),
                line_start: Cell::new(0),
            });
            state!(own.start)
        }
        Some(Content::Flow) => flow(p, id),
        Some(Content::Content) => {
            let own = Rc::new(Paragraph {
                id,
                previous: Cell::new(None),
            });
            own.content_start(p)
        }
        Some(Content::Text) => {
            let own = Rc::new(Text { id, table: c::text });
            state!(own.start)
        }
        Some(Content::String) => {
            let own = Rc::new(Text {
                id,
                table: c::string,
            });
            state!(own.start)
        }
    }
}

// Blocks: headings, tables, code, tags and paragraphs, one after another.

fn flow(p: &Parser, id: TokenizerId) -> State {
    let blank: State = State::new(move |p, code| flow_line_end(p, id, code, "lineEndingBlank"));
    let after: State = State::new(move |p, code| flow_line_end(p, id, code, "lineEnding"));
    let paragraph = p.attempt(
        id,
        &c::CONTENT,
        after.clone(),
        State::new(|p, _| p.crash("content always fits")),
    );
    let block = p.attempt_any(id, c::flow, after.clone(), paragraph);
    p.attempt(
        id,
        &c::BLANK_LINE,
        blank,
        c::spaces(id, block, "linePrefix", None),
    )
}

fn flow_line_end(p: &Parser, id: TokenizerId, code: Code, kind: &'static str) -> Next {
    if code != EOF && !line_ending(code) {
        return p.crash("expected eol or eof");
    }
    if code == EOF {
        p.consume(id, code);
        return None;
    }
    p.mark(id, kind, code);
    p.of(id).current.set(None);
    Some(flow(p, id))
}

// The text of a paragraph, and the definitions in front of it.

struct Paragraph {
    id: TokenizerId,
    previous: Cell<Option<TokenId>>,
}

impl Paragraph {
    fn content_start(self: &Rc<Self>, p: &Parser) -> State {
        p.attempt_any(
            self.id,
            c::content_initial,
            state!(self.after_definition),
            state!(self.initial),
        )
    }

    fn after_definition(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code != EOF && !line_ending(code) {
            return p.crash("expected eol or eof");
        }
        if code == EOF {
            p.consume(self.id, code);
            return None;
        }
        p.mark(self.id, "lineEnding", code);
        Some(c::spaces(
            self.id,
            self.content_start(p),
            "linePrefix",
            None,
        ))
    }

    fn initial(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF || line_ending(code) {
            return p.crash("expected anything other than a line ending or EOF");
        }
        p.enter(self.id, "paragraph");
        self.line_start(p, code)
    }

    fn line_start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let previous = self.previous.get();
        let token = p.enter_with(
            self.id,
            "chunkText",
            Token {
                content: Some(Content::Text),
                previous,
                ..Token::default()
            },
        );
        if let Some(previous) = previous {
            p.change(previous, |previous| previous.next = Some(token));
        }
        self.previous.set(Some(token));
        self.data(p, code)
    }

    fn data(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF {
            p.exit(self.id, "chunkText");
            p.exit(self.id, "paragraph");
            p.consume(self.id, code);
            return None;
        }
        p.consume(self.id, code);
        if line_ending(code) {
            p.exit(self.id, "chunkText");
            return Some(state!(self.line_start));
        }
        Some(state!(self.data))
    }
}

// Text: bold words, links, tags in a line and so on.

struct Text {
    id: TokenizerId,
    table: Table,
}

impl Text {
    fn next(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.attempt_any(
            self.id,
            self.table,
            state!(self.start),
            state!(self.not_text),
        )(p, code)
    }

    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if self.at_break(p, code) {
            self.next(p, code)
        } else {
            self.not_text(p, code)
        }
    }

    fn not_text(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF {
            p.consume(self.id, code);
            return None;
        }
        p.enter(self.id, "data");
        p.consume(self.id, code);
        Some(state!(self.data))
    }

    fn data(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if self.at_break(p, code) {
            p.exit(self.id, "data");
            return self.next(p, code);
        }
        p.consume(self.id, code);
        Some(state!(self.data))
    }

    fn at_break(&self, p: &Parser, code: Code) -> bool {
        code == EOF
            || (self.table)(code).iter().any(|construct| {
                construct
                    .previous
                    .is_none_or(|previous| previous(p, self.id, p.previous(self.id)))
            })
    }
}

// The whole page: which lines belong to which lists and quotes.

/// A quote or list item that is still open, and what is known about it.
type Open = (&'static Construct, Rc<RefCell<Container>>);

struct Document {
    id: TokenizerId,
    stack: RefCell<Vec<Open>>,
    continued: Cell<usize>,
    flow: Cell<Option<TokenizerId>>,
    token: Cell<Option<TokenId>>,
    line_start: Cell<i32>,
}

impl Document {
    fn put_container(&self, p: &Parser, container: Rc<RefCell<Container>>) {
        *p.of(self.id).container.borrow_mut() = container;
    }

    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let item = self.stack.borrow().get(self.continued.get()).cloned();
        let Some((construct, container)) = item else {
            return self.check_new_containers(p, code);
        };
        self.put_container(p, container);
        let Some(continuation) = construct.continuation else {
            return p.crash("expected 'continuation' to be defined on container construct");
        };
        p.attempt(
            self.id,
            continuation,
            state!(self.document_continue),
            state!(self.check_new_containers),
        )(p, code)
    }

    fn document_continue(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        self.continued.set(self.continued.get() + 1);
        if !p.container(self.id).borrow().close_flow {
            return self.start(p, code);
        }
        p.container(self.id).borrow_mut().close_flow = false;
        if self.flow.get().is_some() {
            self.close_flow(p);
        }
        let own = p.of(self.id);
        let before_exits = own.events.borrow().len();
        let Some(before_flow) = self.last_flow(p, 0) else {
            return p.crash("could not find previous flow chunk");
        };
        self.move_exits(p, before_exits, before_flow);
        self.check_new_containers(p, code)
    }

    /// The last piece of blocks that ended, `skip` ones not counted.
    fn last_flow(&self, p: &Parser, skip: usize) -> Option<usize> {
        let own = p.of(self.id);
        let events = own.events.borrow();
        (0..events.len())
            .rev()
            .filter(|at| !events[*at].enter && p.kind(events[*at].token) == "chunkFlow")
            .nth(skip)
    }

    /// Ends the containers that don't go on, at the end of the blocks that were in them.
    fn move_exits(&self, p: &Parser, before_exits: usize, before_flow: usize) {
        let own = p.of(self.id);
        let end = p.end(own.events.borrow()[before_flow].token);
        self.exit_containers(p, self.continued.get());
        let mut events = own.events.borrow_mut();
        let moved = events.split_off(before_exits);
        for event in &moved {
            p.change(event.token, |token| token.end = Some(end));
        }
        events.splice(before_flow + 1..before_flow + 1, moved);
    }

    fn check_new_containers(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let own = p.of(self.id);
        if self.continued.get() == self.stack.borrow().len() {
            let Some(flow) = self.flow.get() else {
                return self.document_continued(p, code);
            };
            let flow = p.of(flow);
            if flow.concrete() {
                return self.flow_start(p, code);
            }
            own.interrupt
                .set(flow.current.get().is_some() && !flow.table_interrupts.get());
        }
        self.put_container(p, Rc::default());
        p.check_for(
            self.id,
            &c::CONTAINER,
            state!(self.new_container),
            state!(self.no_new_container),
        )(p, code)
    }

    fn new_container(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if self.flow.get().is_some() {
            self.close_flow(p);
        }
        self.exit_containers(p, self.continued.get());
        self.document_continued(p, code)
    }

    fn no_new_container(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let now = p.now(self.id);
        p.lazy
            .borrow_mut()
            .insert(now.line, self.continued.get() != self.stack.borrow().len());
        self.line_start.set(now.offset);
        self.flow_start(p, code)
    }

    fn document_continued(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        self.put_container(p, Rc::default());
        p.attempt(
            self.id,
            &c::CONTAINER,
            state!(self.container_continue),
            state!(self.flow_start),
        )(p, code)
    }

    fn container_continue(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let Some(current) = p.of(self.id).current.get() else {
            return p.crash("expected 'currentConstruct' to be defined on tokenizer");
        };
        self.continued.set(self.continued.get() + 1);
        self.stack
            .borrow_mut()
            .push((current, p.container(self.id)));
        self.document_continued(p, code)
    }

    fn flow_start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF {
            if self.flow.get().is_some() {
                self.close_flow(p);
            }
            self.exit_containers(p, 0);
            p.consume(self.id, code);
            return None;
        }
        if self.flow.get().is_none() {
            self.flow
                .set(Some(p.create(Some(Content::Flow), Some(p.now(self.id)))));
        }
        let token = Token {
            content: Some(Content::Flow),
            previous: self.token.get(),
            tokenizer: self.flow.get(),
            ..Token::default()
        };
        p.enter_with(self.id, "chunkFlow", token);
        self.flow_continue(p, code)
    }

    fn flow_continue(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF {
            let token = p.exit(self.id, "chunkFlow");
            self.write_to_child(p, token, true);
            self.exit_containers(p, 0);
            p.consume(self.id, code);
            return None;
        }
        p.consume(self.id, code);
        if line_ending(code) {
            let token = p.exit(self.id, "chunkFlow");
            self.write_to_child(p, token, false);
            self.continued.set(0);
            p.of(self.id).interrupt.set(false);
            return Some(state!(self.start));
        }
        Some(state!(self.flow_continue))
    }

    fn write_to_child(&self, p: &Parser, token: TokenId, ends: bool) {
        let Some(flow) = self.flow.get() else {
            p.crash("expected 'childFlow' to be defined when continuing");
            return;
        };
        let mut stream = p.stream_of(self.id, token);
        if ends {
            stream.push(Chunk::Code(EOF));
        }
        let previous = self.token.replace(Some(token));
        p.change(token, |token| token.previous = previous);
        if let Some(previous) = previous {
            p.change(previous, |previous| previous.next = Some(token));
        }
        let start = p.start(token);
        p.define_skip(flow, start);
        p.write(flow, stream);
        if p.failed() || !p.lazy_line(start.line) {
            return;
        }
        // A line without its `>` or spaces: it belongs to the container only when it goes on with a paragraph in it.
        let line_start = self.line_start.get();
        let goes_on = p.of(flow).events.borrow().iter().any(|event| {
            p.look(event.token, |token| {
                token.start.offset < line_start
                    && token.end.is_none_or(|end| end.offset > line_start)
            })
        });
        if goes_on {
            return;
        }
        let before_exits = p.of(self.id).events.borrow().len();
        let Some(before_flow) = self.last_flow(p, 1) else {
            p.crash("could not find previous flow chunk");
            return;
        };
        self.move_exits(p, before_exits, before_flow);
    }

    fn exit_containers(&self, p: &Parser, size: usize) {
        while self.stack.borrow().len() > size {
            let (construct, container) = self.stack.borrow().last().cloned().unwrap();
            self.put_container(p, container);
            if let Some(exit) = construct.exit {
                exit(p, self.id);
            }
            self.stack.borrow_mut().pop();
        }
    }

    fn close_flow(&self, p: &Parser) {
        if let Some(flow) = self.flow.take() {
            p.write(flow, vec![Chunk::Code(EOF)]);
        }
        self.token.set(None);
        p.container(self.id).borrow_mut().close_flow = false;
    }
}
