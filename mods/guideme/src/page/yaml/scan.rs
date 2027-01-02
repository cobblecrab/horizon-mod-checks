//! From letters to tokens, like the scanner of SnakeYAML 1.33.

use super::{Fail, number::digit};
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Version(i32, i32),
    TagShort(String, String),
    OtherDirective,
    DocumentStart,
    DocumentEnd,
    StreamEnd,
    SequenceStart,
    MappingStart,
    BlockEnd,
    FlowSequenceStart,
    FlowSequenceEnd,
    FlowMappingStart,
    FlowMappingEnd,
    BlockEntry,
    FlowEntry,
    Key,
    Value,
    Alias(String),
    Anchor(String),
    Tag(Option<String>, String),
    Scalar { value: String, plain: bool },
}

/// Something that may turn out to be a key, once a `:` follows.
struct SimpleKey {
    level: i32,
    token: usize,
    required: bool,
    index: usize,
    line: usize,
    column: i64,
}

pub struct Scanner {
    text: Vec<char>,
    index: usize,
    line: usize,
    column: i64,
    done: bool,
    level: i32,
    tokens: VecDeque<Token>,
    taken: usize,
    indent: i64,
    indents: Vec<i64>,
    key_allowed: bool,
    keys: Vec<SimpleKey>,
}

const LIMIT: usize = 3 * 1024 * 1024;
/// The end of the text.
const END: char = '\0';

fn line_break(c: char) -> bool {
    matches!(c, '\n' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn end_or_break(c: char) -> bool {
    c == END || c == '\r' || line_break(c)
}

fn end_blank_break(c: char) -> bool {
    c == ' ' || end_or_break(c)
}

fn end_blank_tab_break(c: char) -> bool {
    c == '\t' || end_blank_break(c)
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
}

fn printable(c: char) -> bool {
    matches!(c, '\u{20}'..='\u{7e}' | '\t' | '\n' | '\r' | '\u{85}' | '\u{a0}'..='\u{d7ff}'
        | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

impl Scanner {
    pub fn new(text: &str) -> Result<Self, Fail> {
        let text: Vec<char> = text.chars().collect();
        if let Some(at) = text.iter().position(|c| !printable(*c)) {
            return Err(Fail(format!(
                "unacceptable code point '{}' (0x{:X}) special characters are not allowed, position {at}",
                text[at], text[at] as u32
            )));
        }
        Ok(Self {
            text,
            index: 0,
            line: 0,
            column: 0,
            done: false,
            level: 0,
            tokens: VecDeque::new(),
            taken: 0,
            indent: -1,
            indents: Vec::new(),
            key_allowed: true,
            keys: Vec::new(),
        })
    }

    pub fn fail<T>(&self, problem: impl AsRef<str>) -> Result<T, Fail> {
        let problem = problem.as_ref();
        Err(Fail(format!(
            "{problem}, line {}, column {}",
            self.line + 1,
            self.column + 1
        )))
    }

    pub fn first(&mut self) -> Result<&Token, Fail> {
        while self.needs_more()? {
            self.fetch()?;
        }
        self.tokens
            .front()
            .ok_or_else(|| Fail("no more tokens".into()))
    }

    pub fn next(&mut self) -> Result<Token, Fail> {
        self.first()?;
        self.taken += 1;
        self.tokens
            .pop_front()
            .ok_or_else(|| Fail("no more tokens".into()))
    }

    fn needs_more(&mut self) -> Result<bool, Fail> {
        if self.done {
            return Ok(false);
        }
        if self.tokens.is_empty() {
            return Ok(true);
        }
        self.drop_old_keys()?;
        Ok(self.keys.first().is_some_and(|key| key.token == self.taken))
    }

    fn peek(&self, ahead: usize) -> char {
        self.text.get(self.index + ahead).copied().unwrap_or(END)
    }

    fn forward(&mut self, length: usize) {
        for _ in 0..length {
            let Some(&c) = self.text.get(self.index) else {
                return;
            };
            self.index += 1;
            let next = self.text.get(self.index);
            if line_break(c) || (c == '\r' && next.is_some_and(|next| *next != '\n')) {
                self.line += 1;
                self.column = 0;
            } else if c != '\u{feff}' {
                self.column += 1;
            }
        }
    }

    fn prefix(&self, length: usize) -> String {
        self.text[self.index..].iter().take(length).collect()
    }

    /// Takes letters without line breaks in them.
    fn take(&mut self, length: usize) -> String {
        let taken = self.prefix(length);
        self.index += length;
        self.column += length as i64;
        taken
    }

    fn length(&self, goes_on: impl Fn(char) -> bool) -> usize {
        let mut length = 0;
        while goes_on(self.peek(length)) {
            length += 1;
        }
        length
    }

    fn skip_blanks(&mut self) {
        while self.peek(0) == ' ' {
            self.forward(1);
        }
    }

    fn unexpected<T>(&self, expected: &str) -> Result<T, Fail> {
        let c = self.peek(0);
        self.fail(format!("expected {expected}, but found {c}({})", c as u32))
    }

    fn fetch(&mut self) -> Result<(), Fail> {
        if self.index > LIMIT {
            return self.fail(format!(
                "The incoming YAML document exceeds the limit: {LIMIT} code points."
            ));
        }
        self.skip_to_token();
        self.drop_old_keys()?;
        self.unwind(self.column);
        let c = self.peek(0);
        let before_blank = end_blank_tab_break(self.peek(1));
        match c {
            END => return self.stream_end(),
            '%' if self.column == 0 => return self.directive(),
            '-' if self.is_separator("---") => return self.document_mark(Token::DocumentStart),
            '-' if before_blank => return self.block_entry(),
            '.' if self.is_separator("...") => return self.document_mark(Token::DocumentEnd),
            '[' => return self.flow_start(Token::FlowSequenceStart),
            '{' => return self.flow_start(Token::FlowMappingStart),
            ']' => return self.flow_end(Token::FlowSequenceEnd),
            '}' => return self.flow_end(Token::FlowMappingEnd),
            ',' => {
                self.key_allowed = true;
                self.remove_key()?;
                self.forward(1);
                self.tokens.push_back(Token::FlowEntry);
                return Ok(());
            }
            '?' if self.level != 0 || before_blank => return self.key(),
            ':' if self.level != 0 || before_blank => return self.value(),
            '*' | '&' => {
                self.save_key()?;
                self.key_allowed = false;
                return self.anchor(c == '&');
            }
            '!' => {
                self.save_key()?;
                self.key_allowed = false;
                return self.tag();
            }
            '|' | '>' if self.level == 0 => {
                self.key_allowed = true;
                self.remove_key()?;
                return self.block_scalar(c == '>');
            }
            '\'' | '"' => {
                self.save_key()?;
                self.key_allowed = false;
                return self.quoted(c);
            }
            _ => {}
        }
        let plain = (!end_blank_tab_break(c) && !"-?:,[]{}#&*!|>'\"%@`".contains(c))
            || (!before_blank && (c == '-' || (self.level == 0 && matches!(c, '?' | ':'))));
        if plain {
            self.save_key()?;
            self.key_allowed = false;
            return self.plain();
        }
        let shown = if c == '\t' {
            "\\t(TAB)".to_owned()
        } else {
            c.to_string()
        };
        self.fail(format!(
            "found character '{shown}' that cannot start any token. (Do not use {shown} for indentation)"
        ))
    }

    fn is_separator(&self, mark: &str) -> bool {
        self.column == 0 && self.separator_here(mark)
    }

    fn separator_here(&self, mark: &str) -> bool {
        self.prefix(3) == mark && end_blank_tab_break(self.peek(3))
    }

    fn drop_old_keys(&mut self) -> Result<(), Fail> {
        let mut at = 0;
        while at < self.keys.len() {
            let key = &self.keys[at];
            if key.line == self.line && self.index - key.index <= 1024 {
                at += 1;
            } else if key.required {
                return self.fail("could not find expected ':'");
            } else {
                self.keys.remove(at);
            }
        }
        Ok(())
    }

    fn save_key(&mut self) -> Result<(), Fail> {
        let required = self.level == 0 && self.indent == self.column;
        if self.key_allowed {
            self.remove_key()?;
            self.keys.push(SimpleKey {
                level: self.level,
                token: self.taken + self.tokens.len(),
                required,
                index: self.index,
                line: self.line,
                column: self.column,
            });
        } else if required {
            return self.fail(
                "A simple key is required only if it is the first token in the current line",
            );
        }
        Ok(())
    }

    fn take_key(&mut self) -> Option<SimpleKey> {
        let at = self.keys.iter().position(|key| key.level == self.level)?;
        Some(self.keys.remove(at))
    }

    fn remove_key(&mut self) -> Result<(), Fail> {
        match self.take_key() {
            Some(key) if key.required => self.fail("could not find expected ':'"),
            _ => Ok(()),
        }
    }

    fn unwind(&mut self, column: i64) {
        if self.level != 0 {
            return;
        }
        while self.indent > column {
            self.indent = self.indents.pop().unwrap_or(-1);
            self.tokens.push_back(Token::BlockEnd);
        }
    }

    fn add_indent(&mut self, column: i64) -> bool {
        let deeper = self.indent < column;
        if deeper {
            self.indents.push(self.indent);
            self.indent = column;
        }
        deeper
    }

    fn stream_end(&mut self) -> Result<(), Fail> {
        self.unwind(-1);
        self.remove_key()?;
        self.key_allowed = false;
        self.keys.clear();
        self.tokens.push_back(Token::StreamEnd);
        self.done = true;
        Ok(())
    }

    fn document_mark(&mut self, token: Token) -> Result<(), Fail> {
        self.unwind(-1);
        self.remove_key()?;
        self.key_allowed = false;
        self.forward(3);
        self.tokens.push_back(token);
        Ok(())
    }

    fn flow_start(&mut self, token: Token) -> Result<(), Fail> {
        self.save_key()?;
        self.level += 1;
        self.key_allowed = true;
        self.forward(1);
        self.tokens.push_back(token);
        Ok(())
    }

    fn flow_end(&mut self, token: Token) -> Result<(), Fail> {
        self.remove_key()?;
        self.level -= 1;
        self.key_allowed = false;
        self.forward(1);
        self.tokens.push_back(token);
        Ok(())
    }

    fn block_entry(&mut self) -> Result<(), Fail> {
        if self.level == 0 {
            if !self.key_allowed {
                return self.fail("sequence entries are not allowed here");
            }
            if self.add_indent(self.column) {
                self.tokens.push_back(Token::SequenceStart);
            }
        }
        self.key_allowed = true;
        self.remove_key()?;
        self.forward(1);
        self.tokens.push_back(Token::BlockEntry);
        Ok(())
    }

    fn key(&mut self) -> Result<(), Fail> {
        if self.level == 0 {
            if !self.key_allowed {
                return self.fail("mapping keys are not allowed here");
            }
            if self.add_indent(self.column) {
                self.tokens.push_back(Token::MappingStart);
            }
        }
        self.key_allowed = self.level == 0;
        self.remove_key()?;
        self.forward(1);
        self.tokens.push_back(Token::Key);
        Ok(())
    }

    fn value(&mut self) -> Result<(), Fail> {
        if let Some(key) = self.take_key() {
            let at = key.token - self.taken;
            self.tokens.insert(at, Token::Key);
            if self.level == 0 && self.add_indent(key.column) {
                self.tokens.insert(at, Token::MappingStart);
            }
            self.key_allowed = false;
        } else {
            if self.level == 0 {
                if !self.key_allowed {
                    return self.fail("mapping values are not allowed here");
                }
                if self.add_indent(self.column) {
                    self.tokens.push_back(Token::MappingStart);
                }
            }
            self.key_allowed = self.level == 0;
        }
        self.forward(1);
        self.tokens.push_back(Token::Value);
        Ok(())
    }

    fn skip_to_token(&mut self) {
        if self.index == 0 && self.peek(0) == '\u{feff}' {
            self.forward(1);
        }
        loop {
            self.skip_blanks();
            if self.peek(0) == '#' {
                let length = self.length(|c| !end_or_break(c));
                self.take(length);
            }
            if self.line_break().is_none() {
                return;
            }
            if self.level == 0 {
                self.key_allowed = true;
            }
        }
    }

    fn line_break(&mut self) -> Option<char> {
        match self.peek(0) {
            c @ ('\r' | '\n' | '\u{85}') => {
                self.forward(if c == '\r' && self.peek(1) == '\n' {
                    2
                } else {
                    1
                });
                Some('\n')
            }
            c @ ('\u{2028}' | '\u{2029}') => {
                self.forward(1);
                Some(c)
            }
            _ => None,
        }
    }

    fn directive(&mut self) -> Result<(), Fail> {
        self.unwind(-1);
        self.remove_key()?;
        self.key_allowed = false;
        self.forward(1);
        let length = self.length(word);
        if length == 0 {
            return self.unexpected("alphabetic or numeric character");
        }
        let name = self.take(length);
        if !end_blank_break(self.peek(0)) {
            return self.unexpected("alphabetic or numeric character");
        }
        let token = match name.as_str() {
            "YAML" => {
                self.skip_blanks();
                let major = self.version_number()?;
                if self.peek(0) != '.' {
                    return self.unexpected("a digit or '.'");
                }
                self.forward(1);
                let minor = self.version_number()?;
                if !end_blank_break(self.peek(0)) {
                    return self.unexpected("a digit or ' '");
                }
                Token::Version(major, minor)
            }
            "TAG" => {
                self.skip_blanks();
                let handle = self.tag_handle()?;
                if self.peek(0) != ' ' {
                    return self.unexpected("' '");
                }
                self.skip_blanks();
                let prefix = self.tag_uri()?;
                if !end_blank_break(self.peek(0)) {
                    return self.unexpected("' '");
                }
                Token::TagShort(handle, prefix)
            }
            _ => {
                let length = self.length(|c| !end_or_break(c));
                self.forward(length);
                Token::OtherDirective
            }
        };
        self.rest_of_line()?;
        self.tokens.push_back(token);
        Ok(())
    }

    /// Only a comment may follow on this line.
    fn rest_of_line(&mut self) -> Result<(), Fail> {
        self.skip_blanks();
        if self.peek(0) == '#' {
            let length = self.length(|c| !end_or_break(c));
            self.take(length);
        }
        if self.peek(0) != END && self.line_break().is_none() {
            return self.unexpected("a comment or a line break");
        }
        Ok(())
    }

    fn version_number(&mut self) -> Result<i32, Fail> {
        let length = self.length(|c| digit(c, 10).is_some());
        if length == 0 {
            return self.unexpected("a digit");
        }
        let digits = self.take(length);
        super::number::whole(&digits, 10)
            .and_then(|number| number.as_int())
            .ok_or_else(|| Fail(format!("For input string: \"{digits}\"")))
    }

    fn anchor(&mut self, is_anchor: bool) -> Result<(), Fail> {
        self.forward(1);
        let length = self.length(|c| !end_blank_tab_break(c) && !":,[]{}/.*&".contains(c));
        if length == 0 {
            return self.unexpected("the name of an anchor");
        }
        let name = self.take(length);
        let c = self.peek(0);
        if !end_blank_tab_break(c) && !"?:,]}%@`".contains(c) {
            return self.unexpected("the end of the name of an anchor");
        }
        self.tokens.push_back(if is_anchor {
            Token::Anchor(name)
        } else {
            Token::Alias(name)
        });
        Ok(())
    }

    fn tag(&mut self) -> Result<(), Fail> {
        let c = self.peek(1);
        let (handle, suffix) = if c == '<' {
            self.forward(2);
            let suffix = self.tag_uri()?;
            if self.peek(0) != '>' {
                return self.unexpected("'>'");
            }
            self.forward(1);
            (None, suffix)
        } else if end_blank_tab_break(c) {
            self.forward(1);
            (None, "!".to_owned())
        } else {
            let mut length = 1;
            while !end_blank_break(self.peek(length)) && self.peek(length) != '!' {
                length += 1;
            }
            let handle = if self.peek(length) == '!' {
                self.tag_handle()?
            } else {
                self.forward(1);
                "!".to_owned()
            };
            (Some(handle), self.tag_uri()?)
        };
        if !end_blank_break(self.peek(0)) {
            return self.unexpected("' '");
        }
        self.tokens.push_back(Token::Tag(handle, suffix));
        Ok(())
    }

    fn tag_handle(&mut self) -> Result<String, Fail> {
        if self.peek(0) != '!' {
            return self.unexpected("'!'");
        }
        let mut length = 1;
        if self.peek(1) != ' ' {
            while word(self.peek(length)) {
                length += 1;
            }
            if self.peek(length) != '!' {
                self.forward(length);
                return self.unexpected("'!'");
            }
            length += 1;
        }
        Ok(self.take(length))
    }

    fn tag_uri(&mut self) -> Result<String, Fail> {
        let mut found = String::new();
        let mut length = 0;
        loop {
            let c = self.peek(length);
            if c == '%' {
                found.push_str(&self.take(length));
                length = 0;
                found.push_str(&self.tag_escapes()?);
            } else if word(c) || (c.is_ascii() && ";/?:@&=+$,_.!~*'()[]".contains(c)) {
                length += 1;
            } else {
                break;
            }
        }
        found.push_str(&self.take(length));
        if found.is_empty() {
            return self.unexpected("URI");
        }
        Ok(found)
    }

    fn tag_escapes(&mut self) -> Result<String, Fail> {
        let mut bytes = Vec::new();
        while self.peek(0) == '%' {
            self.forward(1);
            let digits = self.prefix(2);
            let Some(byte) = super::number::whole(&digits, 16).and_then(|number| number.as_int())
            else {
                return self.fail(format!(
                    "expected URI escape sequence of 2 hexadecimal numbers, but found {digits}"
                ));
            };
            bytes.push(byte as u8);
            self.forward(2);
        }
        String::from_utf8(bytes)
            .or_else(|error| self.fail(format!("expected URI in UTF-8: {error}")))
    }

    fn block_scalar(&mut self, folded: bool) -> Result<(), Fail> {
        self.forward(1);
        let (keep, increment) = self.block_indicators()?;
        self.rest_of_line()?;
        let least = (self.indent + 1).max(1);
        let (indent, mut breaks) = match increment {
            None => {
                let (deepest, breaks) = self.block_indentation();
                (least.max(deepest), breaks)
            }
            Some(increment) => {
                let indent = least + increment - 1;
                (indent, self.block_breaks(indent))
            }
        };
        let mut value = String::new();
        let mut last = None;
        while self.column == indent && self.peek(0) != END {
            value.push_str(&breaks);
            let flush = !matches!(self.peek(0), ' ' | '\t');
            let length = self.length(|c| !end_or_break(c));
            value.push_str(&self.take(length));
            last = self.line_break();
            breaks = self.block_breaks(indent);
            if self.column != indent || self.peek(0) == END {
                break;
            }
            if folded && last == Some('\n') && flush && !matches!(self.peek(0), ' ' | '\t') {
                if breaks.is_empty() {
                    value.push(' ');
                }
            } else {
                value.extend(last);
            }
        }
        if keep != Some(false) {
            value.extend(last);
        }
        if keep == Some(true) {
            value.push_str(&breaks);
        }
        self.tokens.push_back(Token::Scalar {
            value,
            plain: false,
        });
        Ok(())
    }

    /// Whether line breaks at the end stay, and how much deeper the text is.
    fn block_indicators(&mut self) -> Result<(Option<bool>, Option<i64>), Fail> {
        let mut keep = None;
        let mut increment = None;
        for _ in 0..2 {
            let c = self.peek(0);
            if keep.is_none() && matches!(c, '+' | '-') {
                keep = Some(c == '+');
                self.forward(1);
            } else if increment.is_none()
                && let Some(deeper) = digit(c, 10)
            {
                if deeper == 0 {
                    return self
                        .fail("expected indentation indicator in the range 1-9, but found 0");
                }
                increment = Some(i64::from(deeper));
                self.forward(1);
            } else {
                break;
            }
        }
        if !end_blank_break(self.peek(0)) {
            return self.unexpected("chomping or indentation indicators");
        }
        Ok((keep, increment))
    }

    fn block_indentation(&mut self) -> (i64, String) {
        let mut breaks = String::new();
        let mut deepest = 0;
        loop {
            if self.peek(0) == ' ' {
                self.forward(1);
                deepest = deepest.max(self.column);
            } else if let Some(c) = self.line_break() {
                breaks.push(c);
            } else {
                return (deepest, breaks);
            }
        }
    }

    fn block_breaks(&mut self, indent: i64) -> String {
        let mut breaks = String::new();
        loop {
            while self.column < indent && self.peek(0) == ' ' {
                self.forward(1);
            }
            match self.line_break() {
                Some(c) => breaks.push(c),
                None => return breaks,
            }
        }
    }

    fn quoted(&mut self, quote: char) -> Result<(), Fail> {
        // Java's text is made of halves of signs, and two escapes can make one sign together.
        let mut value: Vec<u16> = Vec::new();
        self.forward(1);
        self.quoted_letters(quote == '"', &mut value)?;
        while self.peek(0) != quote {
            self.quoted_blanks(&mut value)?;
            self.quoted_letters(quote == '"', &mut value)?;
        }
        self.forward(1);
        self.tokens.push_back(Token::Scalar {
            value: String::from_utf16_lossy(&value),
            plain: false,
        });
        Ok(())
    }

    fn quoted_letters(&mut self, double: bool, value: &mut Vec<u16>) -> Result<(), Fail> {
        loop {
            let length =
                self.length(|c| !end_blank_tab_break(c) && !matches!(c, '\'' | '"' | '\\'));
            value.extend(self.take(length).encode_utf16());
            match self.peek(0) {
                '\'' if !double && self.peek(1) == '\'' => {
                    value.push(u16::from(b'\''));
                    self.forward(2);
                }
                c @ ('\'' | '"' | '\\') if (c == '\'') == double => {
                    value.push(c as u16);
                    self.forward(1);
                }
                '\\' if double => {
                    self.forward(1);
                    self.escape(value)?;
                }
                _ => return Ok(()),
            }
        }
    }

    fn escape(&mut self, value: &mut Vec<u16>) -> Result<(), Fail> {
        let c = self.peek(0);
        let made = match c {
            '0' => 0,
            'a' => 7,
            'b' => 8,
            't' => 9,
            'n' => 0x0a,
            'v' => 0x0b,
            'f' => 0x0c,
            'r' => 0x0d,
            'e' => 0x1b,
            ' ' | '"' | '\\' => c as u16,
            'N' => 0x85,
            '_' => 0xa0,
            'L' => 0x2028,
            'P' => 0x2029,
            'x' | 'u' | 'U' => {
                let length = match c {
                    'x' => 2,
                    'u' => 4,
                    _ => 8,
                };
                self.forward(1);
                let digits = self.prefix(length);
                let sign = u32::from_str_radix(&digits, 16).ok();
                let Some(sign) = sign.filter(|sign| *sign <= 0x10_ffff && !digits.starts_with('+'))
                else {
                    return self.fail(format!(
                        "expected escape sequence of {length} hexadecimal numbers, but found: {digits}"
                    ));
                };
                match char::from_u32(sign) {
                    Some(sign) => value.extend(sign.encode_utf16(&mut [0; 2]).iter()),
                    None => value.push(sign as u16),
                }
                self.forward(length);
                return Ok(());
            }
            _ => {
                if self.line_break().is_none() {
                    return self.fail(format!("found unknown escape character {c}({})", c as u32));
                }
                let breaks = self.quoted_breaks()?;
                value.extend(breaks.encode_utf16());
                return Ok(());
            }
        };
        value.push(made);
        self.forward(1);
        Ok(())
    }

    fn quoted_blanks(&mut self, value: &mut Vec<u16>) -> Result<(), Fail> {
        let length = self.length(|c| matches!(c, ' ' | '\t'));
        let blanks = self.take(length);
        if self.peek(0) == END {
            return self.fail("found unexpected end of stream");
        }
        match self.line_break() {
            None => value.extend(blanks.encode_utf16()),
            Some(first) => {
                let breaks = self.quoted_breaks()?;
                if first != '\n' {
                    value.push(first as u16);
                } else if breaks.is_empty() {
                    value.push(u16::from(b' '));
                }
                value.extend(breaks.encode_utf16());
            }
        }
        Ok(())
    }

    fn quoted_breaks(&mut self) -> Result<String, Fail> {
        let mut breaks = String::new();
        loop {
            if self.separator_here("---") || self.separator_here("...") {
                return self.fail("found unexpected document separator");
            }
            while matches!(self.peek(0), ' ' | '\t') {
                self.forward(1);
            }
            match self.line_break() {
                Some(c) => breaks.push(c),
                None => return Ok(breaks),
            }
        }
    }

    fn plain(&mut self) -> Result<(), Fail> {
        let mut value = String::new();
        let indent = self.indent + 1;
        let mut blanks = String::new();
        while self.peek(0) != '#' {
            let flow = self.level != 0;
            let mut length = 0;
            loop {
                let c = self.peek(length);
                let after = self.peek(length + 1);
                let ends = end_blank_tab_break(c)
                    || (c == ':'
                        && (end_blank_tab_break(after) || (flow && ",[]{}".contains(after))))
                    || (flow && ",?[]{}".contains(c));
                if ends {
                    break;
                }
                length += 1;
            }
            if length == 0 {
                break;
            }
            self.key_allowed = false;
            value.push_str(&blanks);
            value.push_str(&self.take(length));
            blanks = self.plain_blanks();
            if blanks.is_empty() || self.peek(0) == '#' || (!flow && self.column < indent) {
                break;
            }
        }
        self.tokens.push_back(Token::Scalar { value, plain: true });
        Ok(())
    }

    fn plain_blanks(&mut self) -> String {
        let length = self.length(|c| matches!(c, ' ' | '\t'));
        let blanks = self.take(length);
        let Some(first) = self.line_break() else {
            return blanks;
        };
        self.key_allowed = true;
        // The original forgets to look what follows `---`.
        let ends = |scanner: &Self| scanner.prefix(3) == "---" || scanner.separator_here("...");
        if ends(self) {
            return String::new();
        }
        let mut breaks = String::new();
        loop {
            if self.peek(0) == ' ' {
                self.forward(1);
            } else if let Some(c) = self.line_break() {
                breaks.push(c);
                if ends(self) {
                    return String::new();
                }
            } else {
                break;
            }
        }
        if first != '\n' {
            breaks.insert(0, first);
        } else if breaks.is_empty() {
            breaks.push(' ');
        }
        breaks
    }
}
