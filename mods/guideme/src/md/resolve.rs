//! What happens to the pieces once they are read: which stars belong together, which brackets are a link, and reading
//! what is inside of the bigger pieces. Ports of the resolvers in `guideme.libs.micromark` and of `Subtokenize`.

use super::engine::*;
use std::collections::HashMap;

pub fn all(p: &Parser, resolver: Resolver, events: &mut Vec<Event>, of: TokenizerId) {
    match resolver {
        Resolver::LineSuffixes => line_suffixes(p, events, of),
        Resolver::Attention => attention(p, events, of),
        Resolver::Labels => labels(p, events),
        Resolver::Strikethrough => strikethrough(p, events, of),
    }
}

/// For what stands within bold, crossed out or linked text.
fn inside_span(p: &Parser, events: &mut Vec<Event>, of: TokenizerId) {
    attention(p, events, of);
    merge_data(p, events);
    strikethrough(p, events, of);
}

struct Maker<'a> {
    p: &'a Parser,
    of: TokenizerId,
}

impl Maker<'_> {
    fn token(&self, kind: &'static str, start: At, end: At) -> TokenId {
        self.p.add(Token {
            kind,
            start,
            end: Some(end),
            ..Token::default()
        })
    }

    fn enter(&self, token: TokenId) -> Event {
        Event {
            enter: true,
            token,
            of: self.of,
        }
    }

    fn exit(&self, token: TokenId) -> Event {
        Event {
            enter: false,
            token,
            of: self.of,
        }
    }
}

/// The original stops with an exception when it looks past the end of a list.
fn within<T: Copy>(p: &Parser, list: &[T], index: usize) -> Option<T> {
    let found = list.get(index).copied();
    if found.is_none() {
        p.crash("index out of bounds");
    }
    found
}

/// Joins neighbouring pieces of plain text.
fn merge_data(p: &Parser, events: &mut Vec<Event>) {
    let mut from: Option<usize> = None;
    let mut index = 0;
    while index <= events.len() {
        let data = events
            .get(index)
            .is_some_and(|event| p.kind(event.token) == "data");
        match from {
            None if data => {
                from = Some(index);
                index += 1;
            }
            Some(enter) if !data => {
                if index != enter + 2 {
                    let end = p.end(events[index - 1].token);
                    p.change(events[enter].token, |token| token.end = Some(end));
                    events.drain(enter + 2..index);
                    index = enter + 2;
                }
                from = None;
            }
            _ => {}
        }
        index += 1;
    }
}

/// Blanks at the end of a line, of which two or more begin a new line.
fn line_suffixes(p: &Parser, events: &mut Vec<Event>, of: TokenizerId) {
    let mut at = 1;
    while at <= events.len() {
        let ends = at == events.len() || p.kind(events[at].token) == "lineEnding";
        if !ends || at > events.len() || p.kind(events[at - 1].token) != "data" {
            at += 1;
            continue;
        }
        let data = events[at - 1].token;
        let chunks = p.stream_of(of, data);
        let (start, end) = (p.start(data), p.end(data));
        if p.failed() {
            return;
        }
        let mut index = chunks.len() as i32 - 1;
        let mut buffer = -1;
        let mut size = 0;
        let mut tabs = false;
        while index >= 0 {
            match &chunks[index as usize] {
                Chunk::Text(text) => {
                    let blanks = text.iter().rev().take_while(|unit| **unit == 32).count();
                    size += blanks as i32;
                    buffer = (text.len() - blanks) as i32;
                    if buffer != 0 {
                        break;
                    }
                    buffer = -1;
                }
                Chunk::Code(TAB) => {
                    tabs = true;
                    size += 1;
                }
                Chunk::Code(VIRTUAL_SPACE) => {}
                Chunk::Code(_) => {
                    index += 1;
                    break;
                }
            }
            index -= 1;
        }
        if size != 0 {
            let suffix = at == events.len() || tabs || size < 2;
            let token = Token {
                kind: if suffix {
                    "lineSuffix"
                } else {
                    "hardBreakTrailing"
                },
                start: At {
                    line: end.line,
                    column: end.column - size,
                    offset: end.offset - size,
                    index: start.index + index,
                    buffer: if index != 0 {
                        buffer
                    } else {
                        start.buffer + buffer
                    },
                },
                end: Some(end),
                ..Token::default()
            };
            p.change(data, |data| data.end = Some(token.start));
            if start.offset == token.start.offset {
                p.change(data, |data| *data = token);
            } else {
                let token = p.add(token);
                events.insert(
                    at,
                    Event {
                        enter: true,
                        token,
                        of,
                    },
                );
                events.insert(
                    at + 1,
                    Event {
                        enter: false,
                        token,
                        of,
                    },
                );
                at += 2;
            }
        }
        at += 2;
    }
}

fn size(p: &Parser, token: TokenId) -> i32 {
    p.end(token).offset - p.start(token).offset
}

/// Pairs `*` and `_`.
fn attention(p: &Parser, events: &mut Vec<Event>, of: TokenizerId) {
    let make = Maker { p, of };
    let sequence = |event: Event| p.kind(event.token) == "attentionSequence";
    let mut index = 0;
    while index < events.len() {
        let closing = events[index];
        if !closing.enter || !sequence(closing) || !p.look(closing.token, |token| token.close) {
            index += 1;
            continue;
        }
        let sign = p.slice(of, closing.token, false).first().copied();
        for open in (0..index).rev() {
            let opening = events[open];
            if opening.enter
                || !sequence(opening)
                || !p.look(opening.token, |token| token.open)
                || p.slice(of, opening.token, false).first().copied() != sign
            {
                continue;
            }
            let (before, after) = (size(p, opening.token), size(p, closing.token));
            let both = p.look(opening.token, |token| token.close)
                || p.look(closing.token, |token| token.open);
            if both && after % 3 != 0 && (before + after) % 3 == 0 {
                continue;
            }
            let strong = before > 1 && after > 1;
            let using = if strong { 2 } else { 1 };
            let kinds = if strong {
                ["strongSequence", "strongText", "strong"]
            } else {
                ["emphasisSequence", "emphasisText", "emphasis"]
            };
            let (open_end, close_start) = (p.end(opening.token), p.start(closing.token));
            let (start, end) = (open_end.moved(-using), close_start.moved(using));
            let first = make.token(kinds[0], start, open_end);
            let last = make.token(kinds[0], close_start, end);
            let text = make.token(kinds[1], open_end, close_start);
            let group = make.token(kinds[2], start, end);
            p.change(opening.token, |token| token.end = Some(start));
            p.change(closing.token, |token| token.start = end);
            let mut next = Vec::new();
            if size(p, opening.token) != 0 {
                next.extend([make.enter(opening.token), make.exit(opening.token)]);
            }
            next.extend([
                make.enter(group),
                make.enter(first),
                make.exit(first),
                make.enter(text),
            ]);
            let mut inner = events[open + 1..index].to_vec();
            inside_span(p, &mut inner, of);
            next.append(&mut inner);
            next.extend([
                make.exit(text),
                make.enter(last),
                make.exit(last),
                make.exit(group),
            ]);
            let rest = size(p, closing.token) != 0;
            if rest {
                next.extend([make.enter(closing.token), make.exit(closing.token)]);
            }
            let added = next.len();
            if open == 0 {
                p.crash("index out of bounds");
                return;
            }
            events.splice(open - 1..(index + 2).min(events.len()), next);
            index = open + added - if rest { 4 } else { 2 };
            break;
        }
        index += 1;
    }
    for event in events {
        if sequence(*event) {
            p.change(event.token, |token| token.kind = "data");
        }
    }
}

/// Pairs `~`.
fn strikethrough(p: &Parser, events: &mut Vec<Event>, of: TokenizerId) {
    const TEMPORARY: &str = "strikethroughSequenceTemporary";
    let make = Maker { p, of };
    let mut index = 0;
    while index < events.len() {
        let closing = events[index];
        if closing.enter
            && p.look(closing.token, |token| {
                token.kind == TEMPORARY && token.close
            })
        {
            let open = (0..index).rev().find(|open| {
                let opening = events[*open];
                !opening.enter
                    && p.look(opening.token, |token| token.kind == TEMPORARY && token.open)
                    && size(p, opening.token) == size(p, closing.token)
            });
            if let Some(open) = open {
                let opening = events[open].token;
                let closing = closing.token;
                for token in [opening, closing] {
                    p.change(token, |token| token.kind = "strikethroughSequence");
                }
                let whole = make.token("strikethrough", p.start(opening), p.end(closing));
                let text = make.token("strikethroughText", p.end(opening), p.start(closing));
                let mut next = vec![
                    make.enter(whole),
                    make.enter(opening),
                    make.exit(opening),
                    make.enter(text),
                ];
                let mut inner = events[open + 1..index].to_vec();
                inside_span(p, &mut inner, of);
                next.append(&mut inner);
                next.extend([
                    make.exit(text),
                    make.enter(closing),
                    make.exit(closing),
                    make.exit(whole),
                ]);
                let added = next.len();
                if open == 0 {
                    p.crash("index out of bounds");
                    return;
                }
                events.splice(open - 1..(index + 2).min(events.len()), next);
                index = open + added - 2;
            }
        }
        index += 1;
    }
    for event in events {
        p.change(event.token, |token| {
            if token.kind == TEMPORARY {
                token.kind = "data";
            }
        });
    }
}

/// Brackets that turned out to be no link are plain text.
fn labels(p: &Parser, events: &mut Vec<Event>) {
    let mut index = 0;
    while index < events.len() {
        let token = events[index].token;
        let inner = match p.kind(token) {
            "labelImage" => 4,
            "labelLink" | "labelEnd" => 2,
            _ => 0,
        };
        if inner != 0 {
            let from = index + 1;
            events.drain(from..(from + inner).min(events.len()));
            p.change(token, |token| token.kind = "data");
            index += 1;
        }
        index += 1;
    }
}

/// Makes a link or picture of everything from `[` on.
pub fn label_end(p: &Parser, events: &mut Vec<Event>, of: TokenizerId) {
    let make = Maker { p, of };
    let mut offset = 0;
    let mut open = None;
    let mut close = None;
    for index in (0..events.len()).rev() {
        let Event { enter, token, .. } = events[index];
        let kind = p.kind(token);
        if open.is_some() {
            if kind == "link" || (kind == "labelLink" && p.look(token, |token| token.inactive)) {
                break;
            }
            if enter && kind == "labelLink" {
                p.change(token, |token| token.inactive = true);
            }
        } else if close.is_some() {
            if enter
                && matches!(kind, "labelImage" | "labelLink")
                && !p.look(token, |token| token.balanced)
            {
                open = Some(index);
                if kind != "labelLink" {
                    offset = 2;
                    break;
                }
            }
        } else if kind == "labelEnd" {
            close = Some(index);
        }
    }
    let (Some(open), Some(close)) = (open, close) else {
        p.crash("`open` and `close` are supposed to be found");
        return;
    };
    let first = events[open].token;
    let (Some(before), Some(after)) = (
        within(p, events, open + offset + 2),
        close.checked_sub(2).and_then(|at| within(p, events, at)),
    ) else {
        return;
    };
    let last = events[events.len() - 1].token;
    let group = make.token(
        if p.kind(first) == "labelLink" {
            "link"
        } else {
            "image"
        },
        p.start(first),
        p.end(last),
    );
    let label = make.token("label", p.start(first), p.end(events[close].token));
    let text = make.token("labelText", p.end(before.token), p.start(after.token));
    let mut media = vec![make.enter(group), make.enter(label)];
    media.extend_from_slice(&events[open + 1..open + offset + 3]);
    media.push(make.enter(text));
    let (from, to) = (open + offset + 4, close.saturating_sub(3));
    let mut inner = if to > from {
        events[from..to].to_vec()
    } else {
        Vec::new()
    };
    inside_span(p, &mut inner, of);
    media.append(&mut inner);
    media.extend([
        make.exit(text),
        events[close - 2],
        events[close - 1],
        make.exit(label),
    ]);
    media.extend_from_slice(&events[close + 1..]);
    media.push(make.exit(group));
    events.splice(open.., media);
}

/// The text of a heading, without the `#` around it.
pub fn heading(p: &Parser, events: &mut Vec<Event>, of: TokenizerId) {
    let make = Maker { p, of };
    let kind = |index: i32| {
        let event = usize::try_from(index)
            .ok()
            .and_then(|index| events.get(index));
        if event.is_none() {
            p.crash("index out of bounds");
        }
        event.map_or("", |event| p.kind(event.token))
    };
    let mut end = events.len() as i32 - 2;
    let mut start = 3;
    if kind(start) == "whitespace" {
        start += 2;
    }
    if end - 2 > start && kind(end) == "whitespace" {
        end -= 2;
    }
    if kind(end) == "atxHeadingSequence"
        && (start == end - 1 || (end - 4 > start && kind(end - 2) == "whitespace"))
    {
        end -= if start + 1 == end { 2 } else { 4 };
    }
    if end > start && !p.failed() {
        let (start, end) = (start as usize, end as usize);
        let (from, to) = (p.start(events[start].token), p.end(events[end].token));
        let content = make.token("atxHeadingText", from, to);
        let text = make.token("chunkText", from, to);
        p.change(text, |text| text.content = Some(Content::Text));
        events.splice(
            start..=end,
            [
                make.enter(content),
                make.enter(text),
                make.exit(text),
                make.exit(content),
            ],
        );
    }
}

/// Makes a heading of the paragraph above `===` or `---`.
pub fn underline(p: &Parser, events: &mut Vec<Event>, of: TokenizerId) {
    let make = Maker { p, of };
    let mut content = None;
    let mut text = None;
    let mut definition = None;
    for index in (0..events.len()).rev() {
        let Some(event) = within(p, events, index) else {
            return;
        };
        let kind = p.kind(event.token);
        if event.enter {
            if kind == "content" {
                content = Some(index);
                break;
            }
            if kind == "paragraph" {
                text = Some(index);
            }
        } else {
            if kind == "content" {
                events.remove(index);
            }
            // The original looks at the same place again, where by now something else stands.
            if definition.is_none() {
                let Some(event) = within(p, events, index) else {
                    return;
                };
                if p.kind(event.token) == "definition" {
                    definition = Some(index);
                }
            }
        }
    }
    let (Some(text), Some(content)) = (text, content) else {
        p.crash("expected a `text` index to be found");
        return;
    };
    let last = events[events.len() - 1].token;
    let heading = make.token("setextHeading", p.start(events[text].token), p.end(last));
    p.change(events[text].token, |token| token.kind = "setextHeadingText");
    if let Some(definition) = definition {
        events.insert(text, make.enter(heading));
        let own = events[content].token;
        events.insert(definition + 1, make.exit(own));
        let end = p.end(events[definition].token);
        p.change(own, |token| token.end = Some(end));
    } else {
        events[content].token = heading;
    }
    events.push(make.exit(heading));
}

/// One blank at each side of `` ` code ` `` doesn't count.
pub fn code_text(p: &Parser, events: &mut Vec<Event>, _: TokenizerId) {
    let kind = |events: &[Event], index: usize| p.kind(events[index].token);
    let mut head = 3;
    if events.len() < 7 {
        // Shorter ones don't exist, because `` `` `` isn't code.
        p.crash("index out of bounds");
        return;
    }
    let mut tail = events.len() - 4;
    let blank = |kind: &str| matches!(kind, "lineEnding" | "space");
    if blank(kind(events, head))
        && blank(kind(events, tail))
        && (head + 1..tail).any(|index| kind(events, index) == "codeTextData")
    {
        for index in [head, tail] {
            p.change(events[index].token, |token| token.kind = "codeTextPadding");
        }
        head += 2;
        tail -= 2;
    }
    tail += 1;
    let mut from: Option<usize> = None;
    let mut index = head;
    while index <= tail {
        match from {
            None => {
                if index != tail && kind(events, index) != "lineEnding" {
                    from = Some(index);
                }
            }
            Some(enter) if index == tail || kind(events, index) == "lineEnding" => {
                p.change(events[enter].token, |token| token.kind = "codeTextData");
                if index != enter + 2 {
                    let end = p.end(events[index - 1].token);
                    p.change(events[enter].token, |token| token.end = Some(end));
                    events.drain(enter + 2..index);
                    tail -= index - enter - 2;
                    index = enter + 2;
                }
                from = None;
            }
            Some(_) => {}
        }
        index += 1;
    }
}

/// Reads one level further into the bigger pieces. True when nothing is left to read.
pub fn subtokenize(p: &Parser, events: &mut Vec<Event>) -> bool {
    let mut jumps: HashMap<usize, usize> = HashMap::new();
    let mut more = false;
    let mut index = 0;
    while index < events.len() && !p.failed() {
        while let Some(to) = jumps.get(&index) {
            index = *to;
        }
        let Some(event) = within(p, events, index) else {
            return true;
        };
        if event.enter {
            if p.look(event.token, |token| token.content.is_some()) {
                jumps.extend(subcontent(p, events, index));
                let Some(to) = jumps.get(&index) else {
                    p.crash("nothing was read");
                    return true;
                };
                index = *to;
                more = true;
            }
        } else if p.look(event.token, |token| token.container) {
            end_before_blank_lines(p, events, index);
        }
        index += 1;
    }
    !more || p.failed()
}

/// A list or quote ends where its last line with something on it ends.
fn end_before_blank_lines(p: &Parser, events: &mut [Event], index: usize) {
    let mut line: Option<usize> = None;
    let mut ended = false;
    for other in (0..index).rev() {
        let event = events[other];
        if !matches!(p.kind(event.token), "lineEnding" | "lineEndingBlank") {
            ended = true;
            break;
        }
        if event.enter {
            if let Some(line) = line {
                p.change(events[line].token, |token| token.kind = "lineEndingBlank");
            }
            p.change(event.token, |token| token.kind = "lineEnding");
            line = Some(other);
        }
    }
    debug_assert!(ended);
    if let Some(line) = line {
        let end = p.start(events[line].token);
        p.change(events[index].token, |token| token.end = Some(end));
        events[line..=index].rotate_right(1);
    }
}

fn subcontent(p: &Parser, events: &mut Vec<Event>, at: usize) -> HashMap<usize, usize> {
    let Event { token, of, .. } = events[at];
    let (own, content, start) =
        p.look(token, |token| (token.tokenizer, token.content, token.start));
    let reader = own.unwrap_or_else(|| p.create(content, Some(start)));
    // Reads all the lines that belong together, one after another.
    let mut places = Vec::new();
    let mut place = at;
    let mut previous: Option<TokenId> = None;
    let mut current = Some(token);
    while let Some(own) = current {
        while events.get(place).is_some_and(|event| event.token != own) {
            place += 1;
        }
        if place >= events.len() {
            p.crash("index out of bounds");
            return HashMap::new();
        }
        let (tokenizer, before, next, start) = p.look(own, |token| {
            (token.tokenizer, token.previous, token.next, token.start)
        });
        if previous.is_some() && before != previous {
            p.crash("expected previous to match");
            return HashMap::new();
        }
        places.push(place);
        place += 1;
        if tokenizer.is_none() {
            let mut stream = p.stream_of(of, own);
            if next.is_none() {
                stream.push(Chunk::Code(EOF));
            }
            if previous.is_some() {
                p.define_skip(reader, start);
            }
            p.write(reader, stream);
        }
        if p.failed() {
            return HashMap::new();
        }
        previous = Some(own);
        current = next;
    }
    // Cuts what was read in as many pieces as there were lines.
    let children = p.of(reader).events.take();
    let mut breaks = vec![0];
    let mut current = Some(token);
    let release = |own: TokenId| {
        p.change(own, |token| {
            token.tokenizer = None;
            token.previous = None;
            token.next
        })
    };
    for index in 1..children.len() {
        let (child, before) = (children[index], children[index - 1]);
        if !child.enter
            && before.enter
            && p.kind(child.token) == p.kind(before.token)
            && p.start(child.token).line != p.end(child.token).line
        {
            let Some(own) = current else {
                p.crash("expected a current token");
                return HashMap::new();
            };
            breaks.push(index + 1);
            current = release(own);
        }
    }
    if let Some(own) = current {
        if release(own).is_some() {
            p.crash("expected no next token");
            return HashMap::new();
        }
    } else {
        breaks.pop();
    }
    let mut jumps = Vec::new();
    for (index, from) in breaks.iter().enumerate().rev() {
        let to = breaks.get(index + 1).copied().unwrap_or(children.len());
        let Some(start) = places.pop() else {
            p.crash("expected a start position when splicing");
            return HashMap::new();
        };
        let slice = &children[*from..to];
        jumps.push((start as i64, start as i64 + slice.len() as i64 - 1));
        events.splice(start..(start + 2).min(events.len()), slice.iter().copied());
    }
    let mut gaps = HashMap::new();
    let mut adjust = 0;
    for (first, second) in jumps.into_iter().rev() {
        let (Ok(from), Ok(to)) = (
            usize::try_from(adjust + first),
            usize::try_from(adjust + second),
        ) else {
            p.crash("index out of bounds");
            return gaps;
        };
        gaps.insert(from, to);
        adjust += second - first - 1;
    }
    gaps
}
