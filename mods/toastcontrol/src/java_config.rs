//! Settings files as NeoForge keeps them, to the letter: read, judged, put right and written the way `night-config` 3.8.3 and NeoForge's
//! `ModConfigSpec` do it (both read from their classes). `config_file.rs` of other mods reads with a strict TOML reader, and what somebody
//! typed wrongly then sometimes ends differently. `tools/tries/settings-beside-java` holds this one next to Java's own.
use mod_api::{ConfigFileError, ConfigPath};

/// A value as Java's reader understands it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Whole(i64),
    Number(f64),
    Text(String),
    List(Vec<Value>),
    Table(Table),
    /// A date or a time, as Java writes it.
    Time(String),
}

/// A section, with its settings in the order in which they came.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    entries: Vec<Entry>,
    /// Written as `{ a = 1 }`. Nothing can be added to it later.
    inline: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    key: String,
    /// The lines above it, without their `#`.
    comment: Option<String>,
    /// None as long as only its comment was read.
    value: Option<Value>,
}

impl Value {
    pub fn as_bool(&self) -> Option<bool> {
        if let Self::Bool(on) = self { Some(*on) } else { None }
    }
    pub fn as_str(&self) -> Option<&str> {
        if let Self::Text(text) = self { Some(text) } else { None }
    }
    pub fn as_list(&self) -> Option<&[Value]> {
        if let Self::List(list) = self { Some(list) } else { None }
    }
    /// Any number.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Whole(whole) => Some(*whole as f64),
            Self::Number(number) => Some(*number),
            _ => None,
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut text = String::new();
        write_value(self, &mut text);
        f.write_str(&text)
    }
}

impl Table {
    fn is_empty(&self) -> bool {
        self.entries.iter().all(|entry| entry.value.is_none())
    }
    fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|entry| entry.key == key)?.value.as_ref()
    }
    fn entry(&mut self, key: &str) -> &mut Entry {
        let at = self.entries.iter().position(|entry| entry.key == key).unwrap_or_else(|| {
            self.entries.push(Entry { key: key.to_owned(), comment: None, value: None });
            self.entries.len() - 1
        });
        &mut self.entries[at]
    }
    /// The table that holds the last part of a dotted key. The ones on the way are made.
    fn holder<'a>(&mut self, path: &'a [String]) -> Read<(&mut Table, &'a str)> {
        let (last, parents) = path.split_last().ok_or(Unreadable)?;
        let mut table = self;
        for key in parents {
            match table.entry(key).value.get_or_insert_with(|| Value::Table(Table::default())) {
                Value::Table(inner) => table = inner,
                _ => return Err(Unreadable),
            }
        }
        Ok((table, last))
    }
    /// Adds a setting that may not be there yet.
    fn put(&mut self, path: &[String], value: Value) -> Read<()> {
        let (table, key) = self.holder(path)?;
        let entry = table.entry(key);
        if entry.value.is_some() {
            return Err(Unreadable);
        }
        entry.value = Some(value);
        Ok(())
    }
    fn only_tables(&self) -> bool {
        self.entries.iter().filter_map(|entry| entry.value.as_ref()).all(|value| match value {
            Value::Table(_) => true,
            Value::List(list) => matches!(list.first(), Some(Value::Table(_))),
            _ => false,
        })
    }
}

/// Java's reader gives up on the whole file.
#[derive(Debug)]
struct Unreadable;
type Read<T> = Result<T, Unreadable>;

fn sure(right: bool) -> Read<()> {
    if right { Ok(()) } else { Err(Unreadable) }
}

const SPACE: &[char] = &['\t', ' '];
const SPACE_OR_LINE: &[char] = &['\t', ' ', '\n', '\r'];
const KEY_END: &[char] = &['\t', ' ', '=', '.', '\n', '\r', ']', ':'];
const VALUE_END: &[char] = &['\t', ' ', '#', '\n', '\r', ',', ']', '}'];
const TIME_END: &[char] = &['\t', '#', '\n', '\r', ',', ']', '}'];

/// `TomlParser` and its helpers. The names say which.
struct Reader {
    text: Vec<char>,
    at: usize,
    /// The lines with `#` that nothing has taken yet.
    comment: Option<String>,
}

fn read(text: &str) -> Read<Table> {
    let mut reader = Reader { text: text.chars().collect(), at: 0, comment: None };
    let mut root = Table::default();
    reader.table(&mut root)?;
    while let Some(next) = reader.peek(0) {
        let list = next == '[';
        if list {
            reader.at += 1;
        }
        let path = reader.table_name(list)?;
        let (last, parents) = path.split_last().ok_or(Unreadable)?;
        let parent = parent(&mut root, parents)?;
        if let Some(comment) = reader.comment.take() {
            parent.entry(last).comment = Some(comment);
        }
        if list {
            let mut table = Table::default();
            reader.table(&mut table)?;
            match parent.entry(last).value.get_or_insert_with(|| Value::List(Vec::new())) {
                Value::List(tables) => tables.push(Value::Table(table)),
                _ => return Err(Unreadable),
            }
            continue;
        }
        match &mut parent.entry(last).value {
            Some(Value::Table(table)) => {
                sure(table.only_tables())?;
                reader.table(table)?;
            }
            Some(_) => return Err(Unreadable),
            empty => {
                let mut table = Table::default();
                reader.table(&mut table)?;
                *empty = Some(Value::Table(table));
            }
        }
    }
    Ok(root)
}

/// `getSubTable`: the section that a name such as `[a.b.c]` is in.
fn parent<'a>(root: &'a mut Table, path: &[String]) -> Read<&'a mut Table> {
    let mut table = root;
    for key in path {
        table = match table.entry(key).value.get_or_insert_with(|| Value::Table(Table::default())) {
            Value::Table(inner) => inner,
            Value::List(list) if list.iter().all(|one| matches!(one, Value::Table(_))) => match list.last_mut() {
                Some(Value::Table(inner)) => inner,
                _ => return Err(Unreadable),
            },
            _ => return Err(Unreadable),
        };
        sure(!table.inline)?;
    }
    Ok(table)
}

impl Reader {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.text.get(self.at + ahead).copied()
    }
    /// The next letter, which has to be there.
    fn next(&mut self) -> Read<char> {
        let next = self.peek(0).ok_or(Unreadable)?;
        self.at += 1;
        Ok(next)
    }
    fn skip(&mut self, these: &[char]) {
        while self.peek(0).is_some_and(|next| these.contains(&next)) {
            self.at += 1;
        }
    }
    fn after(&mut self, these: &[char]) -> Read<char> {
        self.skip(these);
        self.next()
    }
    fn until(&mut self, stop: &[char]) -> String {
        let begin = self.at;
        while self.peek(0).is_some_and(|next| !stop.contains(&next)) {
            self.at += 1;
        }
        self.text[begin..self.at].iter().collect()
    }
    /// As `until`, but one of them has to come.
    fn up_to(&mut self, stop: &[char]) -> Read<String> {
        let found = self.until(stop);
        sure(self.at < self.text.len())?;
        Ok(found)
    }
    fn line(&mut self) -> String {
        let mut line = self.until(&['\n']);
        if line.ends_with('\r') {
            line.pop();
        }
        line
    }

    fn add_comment(&mut self, lines: Vec<String>) -> Read<()> {
        if lines.is_empty() {
            return Ok(());
        }
        let text = lines.join("\n");
        sure(!text.chars().any(|c| is_control(c) && c != '\t' && c != '\n'))?;
        self.comment = Some(self.comment.take().map_or(text.clone(), |before| format!("{before}\n{text}")));
        Ok(())
    }

    /// `parseNormal`: the settings up to the next section.
    fn table(&mut self, table: &mut Table) -> Read<()> {
        let new = table.is_empty();
        loop {
            let mut comments = Vec::new();
            let first = loop {
                self.skip(SPACE_OR_LINE);
                let next = self.peek(0);
                self.at += usize::from(next.is_some());
                if next != Some('#') {
                    break next;
                }
                comments.push(self.line());
            };
            let Some(first) = first.filter(|first| *first != '[') else {
                return self.add_comment(comments);
            };
            let key = self.dotted_key(first)?;
            self.entry(table, &key, new)?;
            self.skip(SPACE);
            // Without a line end its comment is forgotten, and so the file counts as wrong.
            let Some(after) = self.peek(0) else { return Ok(()) };
            self.at += 1;
            match after {
                '#' => comments.push(self.line()),
                '\n' | '\r' => {}
                _ => return Err(Unreadable),
            }
            self.add_comment(comments)?;
            let comment = self.comment.take();
            let (table, key) = table.holder(&key)?;
            table.entry(key).comment = comment;
        }
    }

    /// `parseInline`: `{ a = 1, b = 2 }`, after its first bracket.
    fn inline_table(&mut self) -> Read<Table> {
        let mut table = Table { inline: true, ..Table::default() };
        let mut more = false;
        loop {
            let first = self.after(SPACE)?;
            if first == '}' {
                sure(!more)?;
                return Ok(table);
            }
            let key = self.dotted_key(first)?;
            self.entry(&mut table, &key, true)?;
            match self.after(SPACE)? {
                '}' => return Ok(table),
                ',' => more = true,
                _ => return Err(Unreadable),
            }
        }
    }

    fn entry(&mut self, table: &mut Table, key: &[String], new: bool) -> Read<()> {
        if new {
            // `checkDuplicateKeyBecauseOfParents`
            let mut inner = &*table;
            for part in &key[..key.len() - 1] {
                match inner.get(part) {
                    None => break,
                    Some(Value::Table(table)) => inner = table,
                    Some(_) => return Err(Unreadable),
                }
            }
        }
        let first = self.after(SPACE)?;
        let value = self.value(first)?;
        table.put(key, value)
    }

    fn table_name(&mut self, list: bool) -> Read<Vec<String>> {
        let mut path = Vec::new();
        loop {
            let first = self.after(SPACE)?;
            sure(first != ']')?;
            path.push(self.key(first)?);
            match self.after(SPACE)? {
                '.' => continue,
                ']' => {}
                _ => return Err(Unreadable),
            }
            sure(!list || self.next()? == ']')?;
            match self.after(SPACE)? {
                '#' => {
                    let line = self.line();
                    self.add_comment(vec![line])?;
                }
                '\n' | '\r' => {}
                _ => return Err(Unreadable),
            }
            return Ok(path);
        }
    }

    fn dotted_key(&mut self, mut first: char) -> Read<Vec<String>> {
        let mut path = Vec::new();
        loop {
            path.push(self.key(first)?);
            match self.after(SPACE)? {
                '=' => return Ok(path),
                '.' => first = self.after(SPACE)?,
                _ => return Err(Unreadable),
            }
        }
    }

    fn key(&mut self, first: char) -> Read<String> {
        match first {
            '"' => self.text(),
            '\'' => self.plain_text(),
            _ => {
                let key = format!("{first}{}", self.up_to(KEY_END)?);
                sure(is_bare(&key))?;
                Ok(key)
            }
        }
    }

    fn value(&mut self, first: char) -> Read<Value> {
        let three = self.peek(0) == Some(first) && self.peek(1) == Some(first);
        Ok(match first {
            '{' => Value::Table(self.inline_table()?),
            '[' => Value::List(self.list()?),
            '\'' | '"' if three => {
                self.at += 2;
                Value::Text(self.long_text(first)?)
            }
            '\'' => Value::Text(self.plain_text()?),
            '"' => Value::Text(self.text()?),
            't' => {
                sure(self.until(VALUE_END) == "rue")?;
                Value::Bool(true)
            }
            'f' => {
                sure(self.until(VALUE_END) == "alse")?;
                Value::Bool(false)
            }
            '+' | '-' => {
                self.at -= 1;
                number(&self.until(VALUE_END))?
            }
            _ => {
                self.at -= 1;
                let found: Vec<char> = self.until(TIME_END).chars().collect();
                let found_text: String = found.iter().collect();
                if found.len() >= 8 && (found[2] == ':' || found[4] == '-' && found[7] == '-') {
                    return Ok(Value::Time(time(&found_text)?));
                }
                let trimmed = trim(&found_text);
                sure(!trimmed.is_empty())?;
                number(trimmed)?
            }
        })
    }

    fn list(&mut self) -> Read<Vec<Value>> {
        let mut list = Vec::new();
        loop {
            let first = self.in_list()?;
            if first == ']' {
                return Ok(list);
            }
            sure(first != ',')?;
            list.push(self.value(first)?);
            match self.in_list()? {
                ']' => return Ok(list),
                ',' => {}
                _ => return Err(Unreadable),
            }
        }
    }
    /// The next letter that isn't in a comment.
    fn in_list(&mut self) -> Read<char> {
        loop {
            let next = self.after(SPACE_OR_LINE)?;
            if next != '#' {
                return Ok(next);
            }
            self.up_to(&['\n'])?;
        }
    }

    /// `"text"`, after its first quote.
    fn text(&mut self) -> Read<String> {
        let mut text = String::new();
        loop {
            match self.next()? {
                '"' => return Ok(text),
                '\\' => {
                    let sign = self.next()?;
                    text.push(self.escaped(sign)?);
                }
                c if is_control(c) && c != '\t' => return Err(Unreadable),
                c => text.push(c),
            }
        }
    }
    /// `'text'`, after its first quote.
    fn plain_text(&mut self) -> Read<String> {
        let text = self.up_to(&['\'', '\n', '\r'])?;
        sure(self.next()? == '\'' && !text.chars().any(|c| is_control(c) && c != '\t'))?;
        Ok(text)
    }
    /// Text between three quotes, after the first three.
    fn long_text(&mut self, quote: char) -> Read<String> {
        let mut text = String::new();
        loop {
            let c = self.next()?;
            if c == quote && self.peek(0) == Some(quote) && self.peek(1) == Some(quote) {
                self.at += 2;
                break;
            }
            if c == '\\' && quote == '"' {
                let sign = self.next()?;
                let line_ends = match sign {
                    '\n' => true,
                    '\r' => self.peek(0).ok_or(Unreadable)? == '\n',
                    '\t' | ' ' => self.line().chars().all(|c| SPACE.contains(&c)),
                    _ => false,
                };
                if line_ends {
                    self.after(SPACE_OR_LINE)?;
                    self.at -= 1;
                } else {
                    text.push(self.escaped(sign)?);
                }
                continue;
            }
            sure(!is_control(c) || SPACE_OR_LINE.contains(&c))?;
            text.push(c);
        }
        // Up to two more quotes belong to the text.
        for _ in 0..2 {
            if self.peek(0) == Some(quote) {
                self.at += 1;
                text.push(quote);
            }
        }
        let without = text.strip_prefix('\n').or_else(|| text.strip_prefix("\r\n"));
        Ok(without.map_or(text.clone(), str::to_owned))
    }

    /// What stands for a letter after `\`.
    fn escaped(&mut self, sign: char) -> Read<char> {
        let digits = match sign {
            '"' | '\\' => return Ok(sign),
            'b' => return Ok('\u{8}'),
            'f' => return Ok('\u{c}'),
            'n' => return Ok('\n'),
            'r' => return Ok('\r'),
            't' => return Ok('\t'),
            'u' => 4,
            'U' => 8,
            _ => return Err(Unreadable),
        };
        let code = self.text.get(self.at..self.at + digits).ok_or(Unreadable)?.iter().collect::<String>();
        self.at += digits;
        char::from_u32(whole(&code, 16)? as u32).ok_or(Unreadable)
    }
}

fn is_control(c: char) -> bool {
    c <= '\u{1f}' || c == '\u{7f}'
}

/// Whether a key needs no quotes.
fn is_bare(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn trim(text: &str) -> &str {
    text.trim_matches(|c| c <= ' ')
}

/// The nought of each script that Java knows digits of (`Character.digit` of Java 25). The other nine follow it.
const NOUGHTS: [u32; 37] = [
    0x30, 0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66, 0xde6, 0xe50, 0xed0, 0xf20, 0x1040, 0x1090,
    0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0,
    0xff10,
];

fn digit_of(c: char, base: u32) -> Option<u32> {
    let code = c as u32;
    let digit = NOUGHTS.iter().find(|&&nought| (nought..nought + 10).contains(&code)).map(|nought| code - nought);
    let letter = || match code {
        0xff21..=0xff26 => Some(code - 0xff21 + 10),
        0xff41..=0xff46 => Some(code - 0xff41 + 10),
        _ => c.to_digit(16),
    };
    digit.or_else(letter).filter(|&digit| digit < base)
}

/// `Utils.parseLong`: too big a number goes around, it's not an error.
fn whole(text: &str, base: u32) -> Read<i64> {
    let (minus, digits) = match text.chars().next().ok_or(Unreadable)? {
        '-' => (true, &text[1..]),
        '+' => (false, &text[1..]),
        _ => (false, text),
    };
    let mut value = 0_i64;
    for digit in digits.chars() {
        let digit = digit_of(digit, base).ok_or(Unreadable)?;
        value = value.wrapping_mul(i64::from(base)).wrapping_add(i64::from(digit));
    }
    Ok(if minus { value.wrapping_neg() } else { value })
}

fn number(text: &str) -> Read<Value> {
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    match unsigned {
        "inf" => return Ok(Value::Number(if text.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY })),
        "nan" => return Ok(Value::Number(f64::NAN)),
        _ => {}
    }
    let base = match text.get(..2).filter(|_| text.chars().count() > 2) {
        Some("0x") => 16,
        Some("0b") => 2,
        Some("0o") => 8,
        _ => 10,
    };
    let digits = without_lines(if base == 10 { text } else { &text[2..] }, base)?;
    let chars: Vec<char> = digits.chars().collect();
    let digit = |at: usize| chars.get(at).is_some_and(char::is_ascii_digit);
    let signed_zero = digits.starts_with("-0") || digits.starts_with("+0");
    if base == 10 && digits.contains(['.', 'e', 'E']) {
        sure(!(chars[0] == '0' && digit(1)) && !(signed_zero && digit(2)))?;
        return java_number(trim(&digits)).map(Value::Number).ok_or(Unreadable);
    }
    if base == 10 {
        sure(!(chars.len() > 1 && chars[0] == '0') && !(signed_zero && digit(2)))?;
    }
    Ok(Value::Whole(whole(&digits, base)?))
}

/// `Double.parseDouble`, which also takes `1.5f`, `1.5d` and, after a sign, `0x1.8p1`.
fn java_number(text: &str) -> Option<f64> {
    let text = text.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(text);
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let Some(hex) = unsigned.strip_prefix("0x").or_else(|| unsigned.strip_prefix("0X")) else { return text.parse().ok() };
    let (digits, power) = hex.split_once(['p', 'P'])?;
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let sure = power.strip_prefix(['-', '+']).unwrap_or(power).bytes().all(|c| c.is_ascii_digit());
    // Behind the 30th digit nothing counts any more.
    let digits: String = format!("{whole}{part}").chars().take(30).collect();
    let skipped = whole.len() as i32 - digits.len() as i32;
    let number = u128::from_str_radix(&digits, 16).ok().filter(|_| sure && !power.is_empty())? as f64;
    let far = if power.starts_with('-') { -3000 } else { 3000 };
    let power = power.parse::<i32>().unwrap_or(far).saturating_add(skipped * 4).clamp(-3000, 3000);
    // In two halves, so that neither is too big or too small by itself.
    let number = if number == 0.0 { 0.0 } else { number * 2_f64.powi(power / 2) * 2_f64.powi(power - power / 2) };
    Some(if text.starts_with('-') { -number } else { number })
}

/// `simplifyNumber`: takes the `_` out, and looks whether each sign has a digit before it.
fn without_lines(text: &str, base: u32) -> Read<String> {
    let mut found = String::new();
    let mut before = None;
    for c in text.chars() {
        let digit = before.is_some_and(|before: char| before.is_ascii() && before.is_digit(base));
        match c {
            '_' => sure(digit)?,
            '.' => {
                sure(digit)?;
                found.push(c);
            }
            'e' if base != 16 => {
                sure(digit)?;
                found.push(c);
            }
            _ => found.push(c),
        }
        before = Some(c);
    }
    sure(!matches!(before, None | Some('_' | '.' | 'e' | 'E' | '-' | '+')))?;
    Ok(found)
}

/// `TemporalParser`, and how `TemporalWriter` writes it again.
fn time(text: &str) -> Read<String> {
    let chars: Vec<char> = trim(text).chars().collect();
    if chars.get(2) == Some(&':') {
        return clock(&chars);
    }
    let part = |from: usize, to: usize| -> Read<i32> { Ok(whole(&chars.get(from..to).ok_or(Unreadable)?.iter().collect::<String>(), 10)? as i32) };
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + i32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return Err(Unreadable),
    };
    sure((1..=days).contains(&day))?;
    let date = format!("{}-{month:02}-{day:02}", padded(year, 4));
    if chars.len() == 10 {
        return Ok(date);
    }
    sure(matches!(chars[10], 'T' | 't' | ' '))?;
    let rest = &chars[11..];
    let Some(at) = rest.iter().position(|c| matches!(c, 'Z' | 'z' | '+' | '-')) else {
        return Ok(format!("{date}T{}", clock(rest)?));
    };
    let zone: String = rest[at..].iter().collect();
    Ok(format!("{date}T{}{}", clock(&rest[..at])?, offset(trim(&zone))?))
}

fn padded(number: i32, digits: usize) -> String {
    let text = number.to_string();
    "0".repeat(digits.saturating_sub(text.len())) + &text
}

fn clock(chars: &[char]) -> Read<String> {
    let part = |from: usize, to: usize| -> Read<i64> { whole(&chars.get(from..to).ok_or(Unreadable)?.iter().collect::<String>(), 10) };
    let (hour, minute, second) = (part(0, 2)?, part(3, 5)?, part(6, 8)?);
    sure((0..24).contains(&hour) && (0..60).contains(&minute) && (0..60).contains(&second))?;
    let mut nanos = 0;
    if chars.len() > 8 {
        let fraction = &chars[9..chars.len().min(18)];
        nanos = whole(&fraction.iter().collect::<String>(), 10)? * 10_i64.pow(9 - fraction.len() as u32);
        sure((0..1_000_000_000).contains(&nanos))?;
    }
    let mut text = format!("{hour:02}:{minute:02}:{second:02}");
    if nanos != 0 {
        // Java drops as many digits at the end as there are zeros anywhere behind the first one.
        let digits = nanos.to_string();
        let zeros = digits[1..].matches('0').count();
        text += &format!(".{}{}", "0".repeat(9 - digits.len()), &digits[..digits.len() - zeros]);
    }
    Ok(text)
}

/// `ZoneOffset.of` and its `getId`.
fn offset(text: &str) -> Read<String> {
    if text == "Z" || text == "z" {
        return Ok("Z".to_owned());
    }
    let sign = text.chars().next().ok_or(Unreadable)?;
    let rest = &text[1..];
    sure(matches!(sign, '+' | '-') && rest.is_ascii())?;
    let parts: Vec<&str> = match rest.len() {
        1 | 2 => vec![rest],
        4 => vec![&rest[..2], &rest[2..]],
        5 if &rest[2..3] == ":" => vec![&rest[..2], &rest[3..]],
        6 => vec![&rest[..2], &rest[2..4], &rest[4..]],
        8 if &rest[2..3] == ":" && &rest[5..6] == ":" => vec![&rest[..2], &rest[3..5], &rest[6..]],
        _ => return Err(Unreadable),
    };
    let mut numbers = [0; 3];
    for (number, part) in numbers.iter_mut().zip(parts) {
        sure(part.bytes().all(|c| c.is_ascii_digit()))?;
        *number = part.parse::<u32>().map_err(|_| Unreadable)?;
    }
    let [hours, minutes, seconds] = numbers;
    sure(minutes < 60 && seconds < 60 && hours * 3600 + minutes * 60 + seconds <= 18 * 3600)?;
    if numbers == [0; 3] {
        return Ok("Z".to_owned());
    }
    let seconds = if seconds == 0 { String::new() } else { format!(":{seconds:02}") };
    Ok(format!("{sign}{hours:02}:{minutes:02}{seconds}"))
}

/// The text as `TomlWriter` writes it.
fn write(root: &Table) -> String {
    let mut text = String::new();
    write_table(root, None, None, false, -1, &mut text);
    text
}

fn write_comment(comment: Option<&str>, level: i32, text: &mut String) {
    for line in lines(comment.unwrap_or_default()) {
        indent(level, text);
        *text += &format!("#{line}\n");
    }
}

/// `StringUtils.splitLines`
fn lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    text.replace("\r\n", "\n").split(['\n', '\r']).map(str::to_owned).collect()
}

fn indent(level: i32, text: &mut String) {
    *text += &"\t".repeat(level.max(0) as usize);
}

/// `writeWithHeader`. `path` is None for the whole file.
fn write_table(table: &Table, path: Option<&str>, comment: Option<&str>, in_list: bool, level: i32, text: &mut String) {
    let (mut simple, mut tables, mut lists) = (Vec::new(), Vec::new(), Vec::new());
    for entry in &table.entries {
        match &entry.value {
            None => {}
            Some(Value::Table(inner)) if !inner.is_empty() => tables.push((entry, inner)),
            Some(Value::List(list)) if !list.is_empty() && list.iter().all(|one| matches!(one, Value::Table(_))) => lists.push((entry, list)),
            Some(value) => simple.push((entry, value)),
        }
    }
    let name = |key: &str| path.map_or_else(|| written_key(key), |path| format!("{path}.{}", written_key(key)));
    let header = |text: &mut String, level: i32| {
        if let Some(path) = path {
            indent(level, text);
            *text += &if in_list { format!("[[{path}]]\n") } else { format!("[{path}]\n") };
        }
    };
    let has_comment = comment.is_some_and(|comment| !comment.is_empty());
    let write_tables = |level: i32, text: &mut String| {
        for (at, (entry, inner)) in tables.iter().enumerate() {
            write_table(inner, Some(&name(&entry.key)), entry.comment.as_deref(), false, level, text);
            if !lists.is_empty() || at + 1 < tables.len() {
                text.push('\n');
            }
        }
    };
    let write_lists = |level: i32, text: &mut String| {
        for (at, (entry, list)) in lists.iter().enumerate() {
            for one in list.iter() {
                if let Value::Table(inner) = one {
                    write_table(inner, Some(&name(&entry.key)), entry.comment.as_deref(), true, level, text);
                }
            }
            if at + 1 < lists.len() {
                text.push('\n');
            }
        }
    };
    // `canBeSkipped`: a section with nothing but other sections in it needs no line of its own.
    if simple.is_empty() && !(tables.is_empty() && lists.is_empty()) && !(has_comment && lists.is_empty()) {
        let mut level = level + 1;
        if in_list {
            header(text, level);
            level += 1;
        }
        write_tables(level, text);
        if in_list {
            level -= 1;
        }
        write_comment(comment, level, text);
        write_lists(level, text);
        return;
    }
    write_comment(comment, level, text);
    header(text, level);
    let level = level + 1;
    for (entry, value) in simple {
        write_comment(entry.comment.as_deref(), level, text);
        indent(level, text);
        *text += &format!("{} = ", written_key(&entry.key));
        write_value(value, text);
        text.push('\n');
    }
    if !tables.is_empty() {
        text.push('\n');
    }
    write_tables(level, text);
    write_lists(level, text);
}

fn written_key(key: &str) -> String {
    if is_bare(key) { key.to_owned() } else { written_text(key) }
}

fn write_value(value: &Value, text: &mut String) {
    match value {
        Value::Bool(on) => *text += &on.to_string(),
        Value::Whole(whole) => *text += &whole.to_string(),
        Value::Number(number) => *text += &written_number(*number),
        Value::Time(time) => *text += time,
        Value::Text(words) => *text += &if is_long(words) { written_long_text(words) } else { written_text(words) },
        Value::List(list) => {
            text.push('[');
            for (at, one) in list.iter().enumerate() {
                *text += if at > 0 { ", " } else { "" };
                write_value(one, text);
            }
            text.push(']');
        }
        Value::Table(table) => {
            text.push('{');
            let entries = table.entries.iter().filter_map(|entry| Some((&entry.key, entry.value.as_ref()?)));
            for (at, (key, value)) in entries.enumerate() {
                *text += &format!("{}{} = ", if at > 0 { ", " } else { "" }, written_key(key));
                write_value(value, text);
            }
            text.push('}');
        }
    }
}

/// As Java's `Double.toString`.
fn written_number(number: f64) -> String {
    if number.is_nan() {
        return "nan".to_owned();
    }
    if number.is_infinite() {
        return if number > 0.0 { "+inf" } else { "-inf" }.to_owned();
    }
    if number == 0.0 || (1e-3..1e7).contains(&number.abs()) {
        return format!("{number:?}");
    }
    // Java gives two digits at least, so that the smallest number of all is 4.9E-324. Right between two it takes the even one.
    let digits = format!("{number:e}").bytes().take_while(|&c| c != b'e').filter(u8::is_ascii_digit).count();
    format!("{number:.*e}", digits.max(2) - 1).replace('e', "E")
}

/// Whether Java writes a text between three quotes.
fn is_long(text: &str) -> bool {
    let ends: Vec<usize> = text.match_indices('\n').map(|(at, _)| at).collect();
    !text.contains('\r') && (ends.len() > 2 || ends.first().is_some_and(|&first| first > 0 && first + 1 < text.len()))
}

fn escape(c: char) -> String {
    match c {
        '\\' => "\\\\".to_owned(),
        '\u{8}' => "\\b".to_owned(),
        '\u{c}' => "\\f".to_owned(),
        c if is_control(c) => format!("\\u{:04X}", c as u32),
        c => c.to_string(),
    }
}

fn written_text(text: &str) -> String {
    let inner: String = text
        .chars()
        .map(|c| match c {
            '"' => "\\\"".to_owned(),
            '\n' => "\\n".to_owned(),
            '\r' => "\\r".to_owned(),
            '\t' => "\\t".to_owned(),
            c => escape(c),
        })
        .collect();
    format!("\"{inner}\"")
}

fn written_long_text(text: &str) -> String {
    let mut out = "\"\"\"".to_owned();
    let lines = lines(text);
    for (number, line) in lines.iter().enumerate() {
        out.push('\n');
        let chars: Vec<char> = line.chars().collect();
        for (at, &c) in chars.iter().enumerate() {
            let ends = at + 1 == chars.len() && number + 1 == lines.len();
            let three = chars.get(at + 1) == Some(&'"') && chars.get(at + 2) == Some(&'"') && at + 3 < chars.len();
            out += &match c {
                '"' if ends || three => "\\\"".to_owned(),
                '\t' => "\t".to_owned(),
                c => escape(c),
            };
        }
    }
    out + "\"\"\""
}

/// What a setting's value is worth.
pub enum Verdict {
    Right,
    /// Not one of the values it can have: the default takes its place.
    Useless,
    Instead(Value),
}

/// A file as the game should use it.
pub struct Checked {
    root: Table,
    /// The text to have in the file. When `right`, it is what was there.
    pub text: String,
    pub right: bool,
    /// Nothing of it could be read, so all of it is the default.
    pub unreadable: bool,
}

impl Checked {
    /// What NeoForge tells in the log about a file that isn't right.
    fn told(&self, name: &str) -> String {
        if self.unreadable {
            return format!("Failed to load config {name}: it can't be read. Attempting to recreate");
        }
        format!("Configuration file {name} is not correct. Correcting")
    }
    /// The value of a setting, such as `General.speed`.
    pub fn get(&self, path: &str) -> Option<&Value> {
        let mut table = &self.root;
        let mut names = path.split('.');
        loop {
            match table.get(names.next()?)? {
                Value::Table(inner) => table = inner,
                value => return names.next().is_none().then_some(value),
            }
        }
    }
}

/// Reads a settings file. `default` is the file as the original writes it the first time, and `judge` gets each setting it has, with the
/// value found for it. Settings and notes the original doesn't have go, missing ones come at the end, and a file that can't be read becomes
/// the default.
pub fn check(default: &str, text: &str, judge: impl Fn(&str, &Value) -> Verdict) -> Checked {
    let wanted = read(default).expect("the default file is right");
    let Ok(mut root) = read(text) else {
        return Checked { text: write(&wanted), root: wanted, right: false, unreadable: true };
    };
    let mut right = true;
    correct(&wanted, &mut root, "", &judge, &mut right);
    let text = if right { text.to_owned() } else { write(&root) };
    Checked { root, text, right, unreadable: false }
}

/// `ModConfigSpec.correct`
fn correct(wanted: &Table, found: &mut Table, path: &str, judge: &impl Fn(&str, &Value) -> Verdict, right: &mut bool) {
    for Entry { key, comment, value } in &wanted.entries {
        let path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
        // One of which only a comment was read comes last, as if it wasn't there at all.
        let entry = found.entry(key);
        match (value, &mut entry.value) {
            (Some(Value::Table(wanted)), Some(Value::Table(inner))) => correct(wanted, inner, &path, judge, right),
            (Some(Value::Table(wanted)), place) => {
                *right = false;
                let mut inner = Table::default();
                correct(wanted, &mut inner, &path, judge, right);
                *place = Some(Value::Table(inner));
            }
            (default, place) => {
                let verdict = place.as_ref().map_or(Verdict::Useless, |value| judge(&path, value));
                let instead = match verdict {
                    Verdict::Right => None,
                    Verdict::Useless => default.clone(),
                    Verdict::Instead(value) => Some(value),
                };
                if instead.is_some() {
                    *right = false;
                    *place = instead;
                }
            }
        }
        if !same_comment(entry.comment.as_deref(), comment.as_deref()) {
            *right = false;
            entry.comment.clone_from(comment);
        }
    }
    let before = found.entries.len();
    found.entries.retain(|entry| wanted.get(&entry.key).is_some());
    *right &= found.entries.len() == before;
}

/// `stringsMatchNormalizingNewLines`: nothing but spaces is no comment.
fn same_comment(one: Option<&str>, other: Option<&str>) -> bool {
    let words = |text: Option<&str>| text.filter(|text| !text.trim().is_empty()).map(|text| text.replace("\r\n", "\n"));
    words(one) == words(other)
}

/// Where a mod's settings files are.
pub trait Folder {
    fn read(&self, name: &str) -> Option<Vec<u8>>;
    fn write(&self, name: &str, bytes: &[u8]);
    fn delete(&self, name: &str);
}

/// The game's config folder.
pub struct Shared<'a> {
    pub mod_id: &'a str,
    pub files: &'a dyn mod_api::ConfigFiles,
}

impl Shared<'_> {
    /// The files the game lets a mod reach are its own, by their names.
    fn with(&self, name: &str, act: impl FnOnce(&ConfigPath) -> Result<(), ConfigFileError>) {
        if let Err(error) = ConfigPath::new(name).and_then(|path| act(&path)) {
            say!("[{}] couldn't change {name}: {error}", self.mod_id);
        }
    }
}

impl Folder for Shared<'_> {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.files.read(&ConfigPath::new(name).ok()?).ok()
    }
    fn write(&self, name: &str, bytes: &[u8]) {
        self.with(name, |path| self.files.write(path, bytes));
    }
    fn delete(&self, name: &str) {
        self.with(name, |path| self.files.delete(path));
    }
}

/// Puts a file right in its folder, when it has to be. The game reads a changed file again.
pub fn put_right(folder: &dyn Folder, mod_id: &str, name: &str, text: &str, checked: &Checked) {
    if checked.right {
        return;
    }
    say!("[{mod_id}] {}", checked.told(name));
    back_up(folder, name, text);
    if checked.text != text {
        folder.write(name, checked.text.as_bytes());
    }
}

/// Keeps a copy of a file about to be put right, as `name-1.toml.bak`. The older copies move one
/// number up, and there are at most five.
fn back_up(folder: &dyn Folder, name: &str, text: &str) {
    let copy = |number: u32| format!("{}-{number}.toml.bak", name.trim_end_matches(".toml"));
    if folder.read(&copy(5)).is_some() {
        folder.delete(&copy(5));
    }
    for number in (1..5).rev() {
        if let Some(bytes) = folder.read(&copy(number)) {
            folder.write(&copy(number + 1), &bytes);
            folder.delete(&copy(number));
        }
    }
    folder.write(&copy(1), text.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    const DEFAULT: &str = "\
#The lamp
[Lamp]
\t#How bright
\t# Range: 0 ~ 9
\tlight = 3
\ton = true

#Everything else
[Rest]

\t#Names
\t[Rest.Names]
\t\tfirst = 1.0
";

    fn small(path: &str, value: &Value) -> Verdict {
        match (path, value.as_number()) {
            ("Lamp.light", Some(0.0..=9.0)) => Verdict::Right,
            ("Lamp.light", Some(_)) => Verdict::Instead(Value::Whole(9)),
            ("Lamp.light", None) => Verdict::Useless,
            _ => Verdict::Right,
        }
    }
    fn after(text: &str) -> String {
        check(DEFAULT, text, small).text
    }

    #[test]
    fn a_right_file_stays_as_it_is() {
        for text in [
            DEFAULT.to_owned(),
            DEFAULT.replace('\t', " ").replace("light = 3", "light=0x5") + "\n\n#end",
            DEFAULT.replace('\n', "\r\n"),
        ] {
            let checked = check(DEFAULT, &text, small);
            assert!(checked.right, "{text}");
            assert_eq!(checked.text, text);
        }
    }

    #[test]
    fn a_wrong_file_is_written_anew() {
        for text in [
            "",
            "Lamp = 3\n",
            "light = = 3\n",
            &format!("\u{feff}{DEFAULT}"),
            &format!("#mine\n{DEFAULT}"),
            &DEFAULT.replace("light = 3", "light = 'x'"),
            &DEFAULT.replace("on = true", "on = true # yes"),
            &DEFAULT.replace("on = true", "on = true\n\toff = 1"),
            &DEFAULT.replace("[Rest]", "[Rest] # x"),
        ] {
            assert!(!check(DEFAULT, text, small).right, "{text}");
            assert_eq!(after(text), DEFAULT, "{text}");
        }
        let changed = after("Lamp = { light = 5_0, on = false }\n[Rest.Names]\nfirst = 3e0");
        let wanted = DEFAULT.replace("= 3\n", "= 9\n").replace("true", "false");
        assert_eq!(changed, wanted.replace("1.0", "3.0"));
    }

    #[test]
    fn what_is_found_keeps_its_place_and_what_is_missing_comes_last() {
        let text = after("[Rest.Names]\nfirst = 2.0\n[Lamp]\non = false\n");
        let wanted = "\
#Everything else
[Rest]

\t#Names
\t[Rest.Names]
\t\tfirst = 2.0

#The lamp
[Lamp]
\ton = false
\t#How bright
\t# Range: 0 ~ 9
\tlight = 3
";
        assert_eq!(text, wanted);
    }

    /// Each as Java's own code did it.
    #[test]
    fn what_is_typed_oddly_ends_as_in_java() {
        // A lone `#` before a section, and a section that is there twice, are no mistakes.
        let (default, section) = (include_str!("client.toml"), "\t[client.visual_options]\n");
        assert!(default.contains(section));
        for text in [default.replace(section, &format!("#\n{section}")), DEFAULT.replace("\n[Rest]\n", "\n[Rest]\n[Rest]\n")] {
            let default = if text.contains("Lamp") { DEFAULT } else { default };
            assert!(check(default, &text, |_, _| Verdict::Right).right, "{text}");
        }
        // In old Mac lines a note takes all that comes after it, but settings without notes stay.
        assert!(after("[Lamp]\ron = false\rlight = 5\r").contains("\ton = false\n\t#How bright\n\t# Range: 0 ~ 9\n\tlight = 5\n"));
        // Java knows no `\x`, so it gives up on the file.
        let checked = check(DEFAULT, "[Lamp]\non = \"\\x41\"\nlight = 5\n", small);
        assert_eq!(checked.text, DEFAULT);
        assert!(checked.told("m.toml").starts_with("Failed to load config m.toml: "));
        assert!(check(DEFAULT, "", small).told("m.toml").ends_with("m.toml is not correct. Correcting"));
    }

    /// A setting of a section in double brackets, typed in a second place: nothing in NeoForge catches that one, and the game ends (B26).
    #[test]
    fn a_file_that_stops_the_original_is_unreadable() {
        let checked = check(DEFAULT, "[[Lamp.Bulb]]\n[Lamp]\nBulb.on = true\n", small);
        assert!(checked.unreadable);
        assert_eq!(checked.text, DEFAULT);
    }

    #[test]
    fn values_are_read_and_written_as_in_java() {
        let one = |typed: &str| Some(read(&format!("a = {typed}\n")).ok()?.get("a")?.to_string());
        for (typed, written) in [
            ("[ 'x' , \"y\",\n #n\n]", r#"["x", "y"]"#),
            ("9223372036854775808", "-9223372036854775808"),
            ("[0x1F, 1_000, +5, -0]", "[31, 1000, 5, 0]"),
            ("[1e3, 1.5f, 1e400, -nan, 4.9e-324, 1e-5]", "[1000.0, 1.5, +inf, nan, 4.9E-324, 1.0E-5]"),
            ("836105396636319.295394", "8.361053966363192E14"),
            ("[1979-05-27 07:32:00z, 07:32:00.500, 1979-05-27]", "[1979-05-27T07:32:00Z, 07:32:00.5, 1979-05-27]"),
            ("{ a = 1, 'b c' = [] }", r#"{a = 1, "b c" = []}"#),
            ("'''\na\nb'''", "\"\"\"\na\nb\"\"\""),
            ("\u{663}", "3"),
        ] {
            assert_eq!(one(typed).as_deref(), Some(written), "{typed}");
        }
        for typed in ["01", "1__0", "1_", "[,]", "[1,,2]", "tru", "\"\\x41\"", "{a = 1,}", "1979-02-30", "25:00:00", "'a", "1 2"] {
            assert_eq!(one(typed), None, "{typed}");
        }
    }

    #[test]
    fn five_older_copies_stay() {
        #[derive(Default)]
        struct Files(RefCell<BTreeMap<String, String>>);
        impl Folder for Files {
            fn read(&self, name: &str) -> Option<Vec<u8>> {
                Some(self.0.borrow().get(name)?.clone().into_bytes())
            }
            fn write(&self, name: &str, bytes: &[u8]) {
                let text = String::from_utf8(bytes.to_vec()).unwrap();
                self.0.borrow_mut().insert(name.to_owned(), text);
            }
            fn delete(&self, name: &str) {
                self.0.borrow_mut().remove(name).unwrap();
            }
        }
        let files = Files::default();
        for text in ["a", "b", "c", "d", "e", "f", "g"] {
            back_up(&files, "m-server.toml", text);
        }
        let files = files.0.into_inner();
        let names: Vec<_> = (1..=5).map(|i| format!("m-server-{i}.toml.bak")).collect();
        assert_eq!(files.keys().cloned().collect::<Vec<_>>(), names);
        assert_eq!(files.into_values().collect::<String>(), "gfedc");
    }
}
