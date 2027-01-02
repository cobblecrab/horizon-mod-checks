//! Tables. A port of `GfmTableSyntax`.

use super::Align;
use super::constructs::{flow, is, spaces};
use super::engine::*;
use std::cell::Cell;
use std::rc::Rc;

pub static TABLE: Construct = {
    let mut own = Construct::new(|_, context, ok, nok| {
        let own = Rc::new(Table {
            context,
            ok,
            nok,
            token: Cell::new(0),
            columns: Cell::new(0),
            seen_divider: Cell::new(false),
            has_dash: Cell::new(false),
            body: Cell::new(false),
        });
        state!(own.start)
    });
    own.resolve = Some(resolve);
    own
};

struct Table {
    context: Context,
    ok: State,
    nok: State,
    token: Cell<TokenId>,
    columns: Cell<usize>,
    seen_divider: Cell<bool>,
    has_dash: Cell<bool>,
    /// Past the line of dashes. The original has every step twice, for the head and for the body.
    body: Cell<bool>,
}

fn ends(code: Code) -> bool {
    code == EOF || line_ending(code)
}

impl Table {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        self.token.set(p.enter(id, "table"));
        p.enter(id, "tableHead");
        p.enter(id, "tableRow");
        if is(code, '|') {
            return self.divider(p, code);
        }
        self.columns.set(1);
        p.enter(id, "temporaryTableCellContent");
        if line_ending_or_space(code) {
            return p.crash("expected non-space");
        }
        self.content(p, code)
    }

    fn divider(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.mark(self.context.id, "tableCellDivider", code);
        self.seen_divider.set(true);
        Some(state!(self.cell_break))
    }

    fn cell_break(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        if ends(code) {
            return if self.body.get() {
                self.body_row_end(p, code)
            } else {
                self.head_end(p, code)
            };
        }
        if space(code) {
            p.enter(id, "whitespace");
            p.consume(id, code);
            return Some(state!(self.blanks));
        }
        if self.seen_divider.replace(false) {
            self.columns.set(self.columns.get() + 1);
        }
        if is(code, '|') {
            return self.divider(p, code);
        }
        p.enter(id, "temporaryTableCellContent");
        self.content(p, code)
    }

    fn blanks(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if space(code) {
            p.consume(self.context.id, code);
            return Some(state!(self.blanks));
        }
        p.exit(self.context.id, "whitespace");
        self.cell_break(p, code)
    }

    fn content(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF || is(code, '|') || line_ending_or_space(code) {
            p.exit(self.context.id, "temporaryTableCellContent");
            return self.cell_break(p, code);
        }
        p.consume(self.context.id, code);
        Some(if is(code, '\\') {
            state!(self.escape)
        } else {
            state!(self.content)
        })
    }

    fn escape(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '\\') || is(code, '|') {
            p.consume(self.context.id, code);
            return Some(state!(self.content));
        }
        self.content(p, code)
    }

    fn head_end(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF {
            return (self.nok)(p, code);
        }
        let id = self.context.id;
        p.exit(id, "tableRow");
        p.exit(id, "tableHead");
        // While something only looks whether a table may interrupt it, the original leaves this as it is.
        let looking = self.context.interrupted;
        let before = p.of(id).interrupt.get();
        p.of(id).interrupt.set(before || !looking);
        let fits: State = {
            let own = self.clone();
            State::new(move |p, code| {
                p.of(id).interrupt.set(before);
                p.enter(id, "tableDelimiterRow");
                own.delimiters(p, code)
            })
        };
        let nok = self.nok.clone();
        let other: State = State::new(move |p, code| {
            p.of(id).interrupt.set(before);
            nok(p, code)
        });
        p.attempt(id, &ROW_END, fits, other)(p, code)
    }

    fn align(&self, p: &Parser, how: impl FnOnce(&mut Vec<Option<Align>>)) {
        p.change(self.token.get(), |token| how(&mut token.align));
    }

    fn delimiters(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.context.id;
        if ends(code) {
            return self.delimiters_end(p, code);
        }
        if space(code) {
            return self.delimiter_blank(p, code);
        }
        if is(code, '-') {
            self.align(p, |align| align.push(None));
            return self.dash(p, code);
        }
        if is(code, ':') {
            p.mark(id, "tableDelimiterAlignment", code);
            self.align(p, |align| align.push(Some(Align::Left)));
            return Some(state!(self.after_left));
        }
        if is(code, '|') {
            p.mark(id, "tableCellDivider", code);
            return Some(state!(self.delimiters));
        }
        (self.nok)(p, code)
    }

    fn delimiter_blank(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.context.id, "whitespace");
        p.consume(self.context.id, code);
        Some(state!(self.delimiter_blanks))
    }

    fn delimiter_blanks(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if space(code) {
            p.consume(self.context.id, code);
            return Some(state!(self.delimiter_blanks));
        }
        p.exit(self.context.id, "whitespace");
        self.delimiters(p, code)
    }

    fn dash(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.context.id, "tableDelimiterFiller");
        p.consume(self.context.id, code);
        self.has_dash.set(true);
        Some(state!(self.filler))
    }

    fn filler(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '-') {
            p.consume(self.context.id, code);
            return Some(state!(self.filler));
        }
        p.exit(self.context.id, "tableDelimiterFiller");
        if is(code, ':') {
            p.mark(self.context.id, "tableDelimiterAlignment", code);
            self.align(p, |align| {
                if let Some(last) = align.last_mut() {
                    *last = Some(if *last == Some(Align::Left) {
                        Align::Center
                    } else {
                        Align::Right
                    });
                }
            });
            return Some(state!(self.after_right));
        }
        self.delimiters(p, code)
    }

    fn after_left(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '-') {
            self.dash(p, code)
        } else {
            (self.nok)(p, code)
        }
    }

    fn after_right(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if ends(code) {
            return self.delimiters_end(p, code);
        }
        if space(code) {
            return self.delimiter_blank(p, code);
        }
        if is(code, '|') {
            p.mark(self.context.id, "tableCellDivider", code);
            return Some(state!(self.delimiters));
        }
        (self.nok)(p, code)
    }

    fn delimiters_end(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.context.id, "tableDelimiterRow");
        let columns = p.look(self.token.get(), |token| token.align.len());
        if !self.has_dash.get() || self.columns.get() != columns {
            return (self.nok)(p, code);
        }
        if code == EOF {
            return self.close(p, code);
        }
        self.next_row(p, state!(self.body_start), state!(self.close))(p, code)
    }

    fn next_row(&self, p: &Parser, row: State, close: State) -> State {
        let id = self.context.id;
        let row = p.attempt(
            id,
            &ROW_END,
            spaces(id, row, "linePrefix", Some(4)),
            close.clone(),
        );
        p.check_for(id, &PREFIXED_OR_BLANK, close, row)
    }

    fn close(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.context.id, "table");
        (self.ok)(p, code)
    }

    fn body_start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        self.body.set(true);
        p.enter(self.context.id, "tableBody");
        self.row(p, code)
    }

    fn row(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.context.id, "tableRow");
        if is(code, '|') {
            return self.divider(p, code);
        }
        p.enter(self.context.id, "temporaryTableCellContent");
        self.content(p, code)
    }

    fn body_row_end(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.context.id, "tableRow");
        if code == EOF {
            return self.close_body(p, code);
        }
        self.next_row(p, state!(self.row), state!(self.close_body))(p, code)
    }

    fn close_body(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.context.id, "tableBody");
        self.close(p, code)
    }
}

/// The end of a row, when nothing else begins in the next line.
static ROW_END: Construct = Construct::partial(|_, context, ok, nok| {
    let id = context.id;
    let prefixed: State = State::new(move |p, code| {
        if p.on_lazy_line(id) || ends(code) {
            return nok(p, code);
        }
        p.of(id).table_interrupts.set(true);
        let after = |next: State| -> State {
            State::new(move |p, code| {
                p.of(id).table_interrupts.set(false);
                next(p, code)
            })
        };
        p.check_any(id, flow, after(nok.clone()), after(ok.clone()))(p, code)
    });
    State::new(move |p, code| {
        p.mark(id, "lineEnding", code);
        Some(spaces(id, prefixed.clone(), "linePrefix", None))
    })
});

/// Is the next line empty, or far to the right?
static PREFIXED_OR_BLANK: Construct = Construct::partial(|_, context, ok, nok| {
    fn blanks(id: TokenizerId, size: i32, ok: State, nok: State) -> State {
        State::new(move |p, code| {
            if code == VIRTUAL_SPACE || code == SPACE {
                p.consume(id, code);
                return Some(if size == 3 {
                    ok.clone()
                } else {
                    blanks(id, size + 1, ok.clone(), nok.clone())
                });
            }
            if code == EOF || line_ending_or_space(code) {
                ok(p, code)
            } else {
                nok(p, code)
            }
        })
    }
    let id = context.id;
    State::new(move |p, code| {
        p.enter(id, "check");
        p.consume(id, code);
        Some(blanks(id, 0, ok.clone(), nok.clone()))
    })
});

/// Puts the pieces of a row together to cells.
fn resolve(p: &Parser, events: &mut Vec<Event>, of: TokenizerId) {
    let mut in_head = false;
    let mut in_delimiters = false;
    let mut in_row = false;
    let mut content: Option<(usize, usize)> = None;
    let mut cell_start: Option<usize> = None;
    let mut seen_cell = false;
    let event = |enter: bool, token: TokenId| Event { enter, token, of };
    let mut index = 0;
    while index < events.len() {
        let token = events[index].token;
        let kind = p.kind(token);
        if in_row {
            if kind == "temporaryTableCellContent" {
                content = Some((content.map_or(index, |(from, _)| from), index));
            }
            if matches!(kind, "tableCellDivider" | "tableRow")
                && let Some((from, to)) = content.take()
            {
                let (start, end) = (p.start(events[from].token), p.end(events[to].token));
                let piece = Token {
                    start,
                    end: Some(end),
                    ..Token::default()
                };
                let content = p.add(Token {
                    kind: "tableContent",
                    ..piece.clone()
                });
                let text = p.add(Token {
                    kind: "chunkText",
                    content: Some(Content::Text),
                    ..piece
                });
                let new = [
                    event(true, content),
                    event(true, text),
                    event(false, text),
                    event(false, content),
                ];
                events.splice(from..=to, new);
                index = index + 3 + from - to;
            }
        }
        let divider = kind == "tableCellDivider";
        if !events[index].enter
            && let Some(start) = cell_start
            && start + usize::from(!seen_cell) < index
            && (divider
                || (kind == "tableRow"
                    && (start + 3 < index || p.kind(events[start].token) != "whitespace")))
        {
            let cell = p.add(Token {
                kind: if in_delimiters {
                    "tableDelimiter"
                } else if in_head {
                    "tableHeader"
                } else {
                    "tableData"
                },
                start: p.start(events[start].token),
                end: Some(p.end(events[index].token)),
                ..Token::default()
            });
            events.insert(index + usize::from(divider), event(false, cell));
            events.insert(start, event(true, cell));
            index += 2;
            cell_start = Some(index + 1);
            seen_cell = true;
        }
        match kind {
            "tableRow" | "tableDelimiterRow" => {
                let enter = events[index].enter;
                if kind == "tableRow" {
                    in_row = enter;
                } else {
                    in_delimiters = enter;
                }
                if enter {
                    cell_start = Some(index + 1);
                    seen_cell = false;
                }
            }
            "tableHead" => in_head = events[index].enter,
            _ => {}
        }
        index += 1;
    }
}
