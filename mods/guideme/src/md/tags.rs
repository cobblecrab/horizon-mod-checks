//! Tags such as `<ItemLink id="stone" />`. A port of `guideme.libs.mdx`, with the same words for what is wrong.

use super::constructs::{is, spaces};
use super::engine::*;
use super::tables::{name_part, name_start, unicode_space};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The names of the pieces of a tag.
struct Kinds {
    tag: &'static str,
    marker: &'static str,
    closing: &'static str,
    self_closing: &'static str,
    name: &'static str,
    name_primary: &'static str,
    name_member_marker: &'static str,
    name_member: &'static str,
    name_prefix_marker: &'static str,
    name_local: &'static str,
    spread: [&'static str; 3],
    attribute: &'static str,
    attribute_name: &'static str,
    attribute_primary: &'static str,
    attribute_prefix_marker: &'static str,
    attribute_local: &'static str,
    initializer: &'static str,
    literal: &'static str,
    literal_marker: &'static str,
    literal_value: &'static str,
    expression: [&'static str; 3],
}

macro_rules! kinds {
    ($tag:literal) => {
        Kinds {
            tag: $tag,
            marker: concat!($tag, "Marker"),
            closing: concat!($tag, "ClosingMarker"),
            self_closing: concat!($tag, "SelfClosingMarker"),
            name: concat!($tag, "Name"),
            name_primary: concat!($tag, "NamePrimary"),
            name_member_marker: concat!($tag, "NameMemberMarker"),
            name_member: concat!($tag, "NameMember"),
            name_prefix_marker: concat!($tag, "NamePrefixMarker"),
            name_local: concat!($tag, "NameLocal"),
            spread: [
                concat!($tag, "ExpressionAttribute"),
                concat!($tag, "ExpressionAttributeMarker"),
                concat!($tag, "ExpressionAttributeValue"),
            ],
            attribute: concat!($tag, "Attribute"),
            attribute_name: concat!($tag, "AttributeName"),
            attribute_primary: concat!($tag, "AttributeNamePrimary"),
            attribute_prefix_marker: concat!($tag, "AttributeNamePrefixMarker"),
            attribute_local: concat!($tag, "AttributeNameLocal"),
            initializer: concat!($tag, "AttributeInitializerMarker"),
            literal: concat!($tag, "AttributeValueLiteral"),
            literal_marker: concat!($tag, "AttributeValueLiteralMarker"),
            literal_value: concat!($tag, "AttributeValueLiteralValue"),
            expression: [
                concat!($tag, "AttributeValueExpression"),
                concat!($tag, "AttributeValueExpressionMarker"),
                concat!($tag, "AttributeValueExpressionValue"),
            ],
        }
    };
}

static BLOCK_KINDS: Kinds = kinds!("mdxJsxFlowTag");
static INLINE_KINDS: Kinds = kinds!("mdxJsxTextTag");

/// Tags that fill their lines.
pub static BLOCK: Construct = {
    let mut own = Construct::new(|_, context, ok, nok| block(context.id, ok, nok));
    own.concrete = true;
    own
};

/// A tag in the middle of a line.
pub static INLINE: Construct =
    Construct::new(|_, context, ok, nok| tag(context.id, ok, nok, true, &INLINE_KINDS));

fn block(id: TokenizerId, ok: State, nok: State) -> State {
    let after: State = {
        let nok = nok.clone();
        State::new(move |p, code| {
            if is(code, '<') {
                return block(id, ok.clone(), nok.clone())(p, code);
            }
            if code == EOF || line_ending(code) {
                ok(p, code)
            } else {
                nok(p, code)
            }
        })
    };
    tag(
        id,
        spaces(id, after, "whitespace", None),
        nok,
        false,
        &BLOCK_KINDS,
    )
}

fn tag(id: TokenizerId, ok: State, nok: State, allow_lazy: bool, kinds: &'static Kinds) -> State {
    let own = Rc::new(Reader {
        id,
        ok,
        nok,
        allow_lazy,
        kinds,
        next: RefCell::new(None),
        quote: Cell::new(0),
        column: Cell::new(0),
    });
    state!(own.start)
}

struct Reader {
    id: TokenizerId,
    ok: State,
    nok: State,
    allow_lazy: bool,
    kinds: &'static Kinds,
    /// Where to go on after blanks.
    next: RefCell<Next>,
    quote: Cell<Code>,
    column: Cell<i32>,
}

const NAME: &str = "a character that can start a name, such as a letter, `$`, or `_`";
const ATTRIBUTE: &str = "a character that can start an attribute name, such as a letter, `$`, or `_`; whitespace before attributes; or the end of the tag";
const ATTRIBUTE_OR_VALUE: &str = "a character that can start an attribute name, such as a letter, `$`, or `_`; `=` to initialize a value; or the end of the tag";
const IN_NAME: &str = "a name character such as letters, digits, `$`, or `_`; whitespace before attributes; or the end of the tag";
const IN_ATTRIBUTE: &str = "an attribute name character such as letters, digits, `$`, or `_`; `=` to initialize a value; whitespace before attributes; or the end of the tag";
const LINK: &str = " (note: to create a link in MDX, use `[text](url)`)";
const COMMENT: &str = " (note: JS comments in JSX tags are not supported in MDX)";

fn blank(code: Code) -> bool {
    line_ending_or_space(code) || unicode_space(code)
}

fn starts(code: Code) -> bool {
    code != EOF && name_start(code)
}

fn goes_on(code: Code) -> bool {
    is(code, '-') || (code != EOF && name_part(code))
}

/// `/`, `>` or `{`
fn ends_name(code: Code) -> bool {
    is(code, '/') || is(code, '>') || is(code, '{')
}

fn page_error(p: &Parser, id: TokenizerId, message: String) -> Next {
    p.stop(Fail::Page {
        message,
        at: Some(p.now(id).point()),
    })
}

impl Reader {
    fn wrong(&self, p: &Parser, code: Code, at: &str, expected: &str, note: &str) -> Next {
        let what = if code == EOF {
            "end of file".to_owned()
        } else {
            let character = if is(code, '`') {
                "` ` `".to_owned()
            } else {
                string(&[code as u16])
            };
            format!("character `{character}` (U+{code:04X})")
        };
        page_error(
            p,
            self.id,
            format!("Unexpected {what} {at}, expected {expected}{note}"),
        )
    }

    /// Goes on with `next` after any blanks, from the next character.
    fn then(self: &Rc<Self>, next: State) -> Next {
        self.next.replace(Some(next));
        Some(state!(self.blanks))
    }

    /// The same, from this character.
    fn then_now(self: &Rc<Self>, p: &Parser, code: Code, next: State) -> Next {
        self.next.replace(Some(next));
        self.blanks(p, code)
    }

    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        self.column.set(p.now(self.id).column);
        p.enter(self.id, self.kinds.tag);
        p.mark(self.id, self.kinds.marker, code);
        Some(state!(self.after_start))
    }

    fn after_start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if line_ending_or_space(code) {
            return (self.nok)(p, code);
        }
        self.then_now(p, code, state!(self.before_name))
    }

    fn open_name(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.id, self.kinds.name);
        p.enter(self.id, self.kinds.name_primary);
        p.consume(self.id, code);
        Some(state!(self.primary_name))
    }

    fn before_name(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '/') {
            p.mark(self.id, self.kinds.closing, code);
            return self.then(state!(self.before_closing_name));
        }
        if is(code, '>') {
            return self.end(p, code);
        }
        if starts(code) {
            return self.open_name(p, code);
        }
        let note = if is(code, '!') {
            " (note: to create a comment in MDX, use `{/* text */}`)"
        } else {
            ""
        };
        self.wrong(p, code, "before name", NAME, note)
    }

    fn before_closing_name(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '>') {
            return self.end(p, code);
        }
        if starts(code) {
            return self.open_name(p, code);
        }
        let note = if is(code, '*') || is(code, '/') {
            COMMENT
        } else {
            ""
        };
        self.wrong(p, code, "before name", NAME, note)
    }

    fn primary_name(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if goes_on(code) {
            p.consume(self.id, code);
            return Some(state!(self.primary_name));
        }
        if is(code, '.') || is(code, ':') || ends_name(code) || blank(code) {
            p.exit(self.id, self.kinds.name_primary);
            return self.then_now(p, code, state!(self.after_primary_name));
        }
        self.wrong(
            p,
            code,
            "in name",
            IN_NAME,
            if is(code, '@') { LINK } else { "" },
        )
    }

    fn after_primary_name(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '.') {
            p.mark(self.id, self.kinds.name_member_marker, code);
            return self.then(state!(self.before_member));
        }
        if is(code, ':') {
            p.mark(self.id, self.kinds.name_prefix_marker, code);
            return self.then(state!(self.before_local));
        }
        self.after_name(p, code, "after name")
    }

    fn after_name(self: &Rc<Self>, p: &Parser, code: Code, at: &str) -> Next {
        if ends_name(code) || starts(code) {
            p.exit(self.id, self.kinds.name);
            return self.before_attribute(p, code);
        }
        self.wrong(p, code, at, ATTRIBUTE, "")
    }

    fn before_member(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if starts(code) {
            p.enter(self.id, self.kinds.name_member);
            p.consume(self.id, code);
            return Some(state!(self.member));
        }
        self.wrong(p, code, "before member name", ATTRIBUTE, "")
    }

    fn member(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if goes_on(code) {
            p.consume(self.id, code);
            return Some(state!(self.member));
        }
        if is(code, '.') || ends_name(code) || blank(code) {
            p.exit(self.id, self.kinds.name_member);
            return self.then_now(p, code, state!(self.after_member));
        }
        self.wrong(
            p,
            code,
            "in member name",
            IN_NAME,
            if is(code, '@') { LINK } else { "" },
        )
    }

    fn after_member(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '.') {
            p.mark(self.id, self.kinds.name_member_marker, code);
            return self.then(state!(self.before_member));
        }
        self.after_name(p, code, "after member name")
    }

    fn before_local(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if starts(code) {
            p.enter(self.id, self.kinds.name_local);
            p.consume(self.id, code);
            return Some(state!(self.local));
        }
        let note = is(code, '+') || (code > '.' as Code && code < ':' as Code);
        self.wrong(
            p,
            code,
            "before local name",
            NAME,
            if note { LINK } else { "" },
        )
    }

    fn local(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if goes_on(code) {
            p.consume(self.id, code);
            return Some(state!(self.local));
        }
        if ends_name(code) || blank(code) {
            p.exit(self.id, self.kinds.name_local);
            return self.then_now(p, code, state!(self.after_local));
        }
        self.wrong(p, code, "in local name", IN_NAME, "")
    }

    fn after_local(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        self.after_name(p, code, "after local name")
    }

    fn before_attribute(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '/') {
            p.mark(self.id, self.kinds.self_closing, code);
            return self.then(state!(self.after_slash));
        }
        if is(code, '>') {
            return self.end(p, code);
        }
        if is(code, '{') {
            return self.expression(p, state!(self.after_spread), self.kinds.spread)(p, code);
        }
        if starts(code) {
            p.enter(self.id, self.kinds.attribute);
            p.enter(self.id, self.kinds.attribute_name);
            p.enter(self.id, self.kinds.attribute_primary);
            p.consume(self.id, code);
            return Some(state!(self.attribute_name));
        }
        self.wrong(p, code, "before attribute name", ATTRIBUTE, "")
    }

    fn after_spread(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        self.then_now(p, code, state!(self.before_attribute))
    }

    fn attribute_name(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if goes_on(code) {
            p.consume(self.id, code);
            return Some(state!(self.attribute_name));
        }
        if is(code, ':') || is(code, '=') || ends_name(code) || blank(code) {
            p.exit(self.id, self.kinds.attribute_primary);
            return self.then_now(p, code, state!(self.after_attribute_name));
        }
        self.wrong(p, code, "in attribute name", IN_ATTRIBUTE, "")
    }

    fn after_attribute_name(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, ':') {
            p.mark(self.id, self.kinds.attribute_prefix_marker, code);
            return self.then(state!(self.before_attribute_local));
        }
        if is(code, '=') {
            p.exit(self.id, self.kinds.attribute_name);
            p.mark(self.id, self.kinds.initializer, code);
            return self.then(state!(self.before_value));
        }
        if ends_name(code) || blank(code) || starts(code) {
            p.exit(self.id, self.kinds.attribute_name);
            p.exit(self.id, self.kinds.attribute);
            return self.then_now(p, code, state!(self.before_attribute));
        }
        self.wrong(p, code, "after attribute name", ATTRIBUTE_OR_VALUE, "")
    }

    fn before_attribute_local(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if starts(code) {
            p.enter(self.id, self.kinds.attribute_local);
            p.consume(self.id, code);
            return Some(state!(self.attribute_local));
        }
        self.wrong(
            p,
            code,
            "before local attribute name",
            ATTRIBUTE_OR_VALUE,
            "",
        )
    }

    fn attribute_local(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if goes_on(code) {
            p.consume(self.id, code);
            return Some(state!(self.attribute_local));
        }
        if is(code, '=') || ends_name(code) || blank(code) {
            p.exit(self.id, self.kinds.attribute_local);
            p.exit(self.id, self.kinds.attribute_name);
            return self.then_now(p, code, state!(self.after_attribute_local));
        }
        self.wrong(p, code, "in local attribute name", IN_ATTRIBUTE, "")
    }

    fn after_attribute_local(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '=') {
            p.mark(self.id, self.kinds.initializer, code);
            return self.then(state!(self.before_value));
        }
        if ends_name(code) || starts(code) {
            p.exit(self.id, self.kinds.attribute);
            return self.before_attribute(p, code);
        }
        self.wrong(
            p,
            code,
            "after local attribute name",
            ATTRIBUTE_OR_VALUE,
            "",
        )
    }

    fn before_value(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '"') || is(code, '\'') {
            p.enter(self.id, self.kinds.literal);
            p.mark(self.id, self.kinds.literal_marker, code);
            self.quote.set(code);
            return Some(state!(self.quoted_start));
        }
        if is(code, '{') {
            return self.expression(p, state!(self.after_expression), self.kinds.expression)(
                p, code,
            );
        }
        let note = if is(code, '<') {
            " (note: to use an element or fragment as a prop value in MDX, use `{<element />}`)"
        } else {
            ""
        };
        let expected = "a character that can start an attribute value, such as `\"`, `'`, or `{`";
        self.wrong(p, code, "before attribute value", expected, note)
    }

    fn after_expression(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.exit(self.id, self.kinds.attribute);
        self.then_now(p, code, state!(self.before_attribute))
    }

    fn quoted_start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let quote = self.quote.get();
        if code == EOF {
            let expected = format!(
                "a corresponding closing quote `{}`",
                string(&[quote as u16])
            );
            return self.wrong(p, code, "in attribute value", &expected, "");
        }
        if code == quote {
            p.mark(self.id, self.kinds.literal_marker, code);
            p.exit(self.id, self.kinds.literal);
            p.exit(self.id, self.kinds.attribute);
            return self.then(state!(self.before_attribute));
        }
        if line_ending(code) {
            return self.then_now(p, code, state!(self.quoted_start));
        }
        p.enter(self.id, self.kinds.literal_value);
        self.quoted(p, code)
    }

    fn quoted(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF || code == self.quote.get() || line_ending(code) {
            p.exit(self.id, self.kinds.literal_value);
            return self.quoted_start(p, code);
        }
        p.consume(self.id, code);
        Some(state!(self.quoted))
    }

    fn after_slash(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if is(code, '>') {
            return self.end(p, code);
        }
        let note = if is(code, '*') || is(code, '/') {
            COMMENT
        } else {
            ""
        };
        self.wrong(
            p,
            code,
            "after self-closing slash",
            "`>` to end the tag",
            note,
        )
    }

    fn end(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.mark(self.id, self.kinds.marker, code);
        p.exit(self.id, self.kinds.tag);
        Some(self.ok.clone())
    }

    fn blanks(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let id = self.id;
        if line_ending(code) {
            let indent = spaces(id, state!(self.blanks), "linePrefix", Some(4));
            if self.allow_lazy {
                p.mark(id, "lineEnding", code);
                return Some(indent);
            }
            let lazy: State = State::new(move |p, _| {
                let why = "Unexpected lazy line in container, expected line to be prefixed with `>` when in a block quote, whitespace when in a list, etc";
                page_error(p, id, why.to_owned())
            });
            return p.attempt(id, &super::constructs::NON_LAZY_LINE, indent, lazy)(p, code);
        }
        if space(code) || unicode_space(code) {
            p.enter(id, "esWhitespace");
            return self.more_blanks(p, code);
        }
        let next = self.next.borrow().clone();
        match next {
            Some(next) => next(p, code),
            None => p.crash("no state to return to"),
        }
    }

    fn more_blanks(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if line_ending(code) || !(space(code) || unicode_space(code)) {
            p.exit(self.id, "esWhitespace");
            return self.blanks(p, code);
        }
        p.consume(self.id, code);
        Some(state!(self.more_blanks))
    }

    fn expression(&self, p: &Parser, ok: State, kinds: [&'static str; 3]) -> State {
        let prefix = p.width_of_last(self.id, "linePrefix").unwrap_or(0);
        let own = Rc::new(Expression {
            id: self.id,
            ok,
            kinds,
            allow_lazy: self.allow_lazy,
            column: self.column.get(),
            indent: if prefix == 0 { 0 } else { prefix + 1 },
            balance: Cell::new(1),
            line: Cell::new(0),
        });
        state!(own.start)
    }
}

/// `{...}`
struct Expression {
    id: TokenizerId,
    ok: State,
    kinds: [&'static str; 3],
    allow_lazy: bool,
    /// Where the tag began.
    column: i32,
    indent: i32,
    balance: Cell<i32>,
    line: Cell<i32>,
}

impl Expression {
    fn start(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        p.enter(self.id, self.kinds[0]);
        p.mark(self.id, self.kinds[1], code);
        self.line.set(p.now(self.id).line);
        Some(state!(self.at_break))
    }

    fn at_break(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        let ended =
            "Unexpected end of file in expression, expected a corresponding closing brace for `{`";
        if code == EOF {
            return page_error(p, self.id, ended.to_owned());
        }
        if is(code, '}') {
            return self.closing(p, code);
        }
        if line_ending(code) {
            p.mark(self.id, "lineEnding", code);
            let of_tag = if self.column == 0 {
                0
            } else {
                self.column + 4 - p.now(self.id).column
            };
            let indent = self.indent.max(of_tag);
            return Some(if indent == 0 {
                state!(self.at_break)
            } else {
                spaces(self.id, state!(self.at_break), "linePrefix", Some(indent))
            });
        }
        if p.now(self.id).line != self.line.get() && !self.allow_lazy && p.on_lazy_line(self.id) {
            return page_error(p, self.id, ended.to_owned());
        }
        p.enter(self.id, self.kinds[2]);
        self.inside(p, code)
    }

    fn inside(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        if code == EOF || is(code, '}') || line_ending(code) {
            p.exit(self.id, self.kinds[2]);
            return self.at_break(p, code);
        }
        p.consume(self.id, code);
        if is(code, '{') {
            self.balance.set(self.balance.get() + 1);
        }
        Some(state!(self.inside))
    }

    fn closing(self: &Rc<Self>, p: &Parser, code: Code) -> Next {
        self.balance.set(self.balance.get() - 1);
        if self.balance.get() != 0 {
            p.enter(self.id, self.kinds[2]);
            p.consume(self.id, code);
            return Some(state!(self.inside));
        }
        p.mark(self.id, self.kinds[1], code);
        p.exit(self.id, self.kinds[0]);
        Some(self.ok.clone())
    }
}
