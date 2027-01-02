//! Reads JSON the way Gson does for GeckoLib: keys keep their order, a number keeps its own text, and asking a value for another
//! type answers what Gson would.
use std::fmt;

/// One JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// The number as it was written.
    Number(String),
    String(String),
    Array(Vec<Json>),
    /// In the order they were first written. A key that comes twice keeps its last value.
    Object(Vec<(String, Json)>),
}

pub type Result<T> = std::result::Result<T, String>;

impl Json {
    pub fn parse(text: &str) -> Result<Json> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut p = Parser { s: text.as_bytes(), at: 0, depth: 0 };
        // What comes behind the first value is never looked at, as in Java.
        p.value()
    }

    /// `JsonObject.get`: `None` when the key isn't there. An explicit `null` is there.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn object(&self) -> Result<&[(String, Json)]> {
        match self {
            Json::Object(entries) => Ok(entries),
            _ => Err(format!("Not a JSON Object: {self}")),
        }
    }
    pub fn array(&self) -> Result<&[Json]> {
        match self {
            Json::Array(items) => Ok(items),
            _ => Err(format!("Not a JSON Array: {self}")),
        }
    }
    pub fn is_primitive(&self) -> bool {
        matches!(self, Json::Bool(_) | Json::Number(_) | Json::String(_))
    }
    /// `JsonElement.getAsString`: an array of one value answers for that value.
    pub fn as_string(&self) -> Result<String> {
        match self {
            Json::Bool(b) => Ok(b.to_string()),
            Json::Number(n) => Ok(n.clone()),
            Json::String(s) => Ok(s.clone()),
            Json::Array(items) if items.len() == 1 => items[0].as_string(),
            Json::Array(items) => Err(format!("Array must have size 1, but has size {}", items.len())),
            _ => Err(format!("Not a string: {self}")),
        }
    }
    /// `JsonElement.getAsDouble`.
    pub fn as_double(&self) -> Result<f64> {
        let text = self.as_string()?;
        parse_double(&text).ok_or_else(|| format!("For input string: \"{text}\""))
    }
    /// `JsonElement.getAsBoolean`: text counts as well, and anything but "true" is false.
    fn as_bool(&self) -> bool {
        match self {
            Json::Bool(b) => *b,
            Json::Number(s) | Json::String(s) => s.eq_ignore_ascii_case("true"),
            _ => false,
        }
    }

    // What follows is `GsonHelper`: a key that isn't there gives `None`, one of the wrong kind an error.

    pub fn string_at(&self, key: &str) -> Result<Option<String>> {
        match self.get(key) {
            None => Ok(None),
            Some(v) if v.is_primitive() => v.as_string().map(Some),
            Some(v) => Err(format!("Expected {key} to be a string, was {v}")),
        }
    }
    pub fn need_string(&self, key: &str) -> Result<String> {
        self.string_at(key)?.ok_or_else(|| format!("Missing {key}, expected to find a string"))
    }
    pub fn bool_at(&self, key: &str) -> Result<Option<bool>> {
        match self.get(key) {
            None => Ok(None),
            Some(v) if v.is_primitive() => Ok(Some(v.as_bool())),
            Some(v) => Err(format!("Expected {key} to be a Boolean, was {v}")),
        }
    }
    fn number_at(&self, key: &str) -> Result<Option<&str>> {
        match self.get(key) {
            None => Ok(None),
            Some(Json::Number(n)) => Ok(Some(n)),
            Some(v) => Err(format!("Expected {key} to be a number, was {v}")),
        }
    }
    pub fn float_at(&self, key: &str) -> Result<Option<f32>> {
        Ok(self.number_at(key)?.map(|n| n.parse().unwrap_or(f32::NAN)))
    }
    pub fn int_at(&self, key: &str) -> Result<Option<i32>> {
        // `LazilyParsedNumber.intValue`: what comes behind the point is cut off, and a number too big for an int keeps its last bits.
        Ok(self.number_at(key)?.map(|n| match n.parse::<f64>().map_or(0.0, f64::trunc) {
            _ if n.trim_start_matches('-').bytes().all(|b| b.is_ascii_digit()) => {
                let size = n.bytes().filter(u8::is_ascii_digit);
                let size = size.fold(0_i32, |all, b| all.wrapping_mul(10).wrapping_add(i32::from(b - b'0')));
                if n.starts_with('-') { size.wrapping_neg() } else { size }
            }
            v if v.abs() < 9.0e18 => v as i64 as i32,
            _ => 0,
        }))
    }
    pub fn array_at(&self, key: &str) -> Result<Option<&[Json]>> {
        match self.get(key) {
            None => Ok(None),
            Some(Json::Array(items)) => Ok(Some(items)),
            Some(v) => Err(format!("Expected {key} to be a JsonArray, was {v}")),
        }
    }
    pub fn object_at(&self, key: &str) -> Result<Option<&Json>> {
        match self.get(key) {
            None => Ok(None),
            Some(v @ Json::Object(_)) => Ok(Some(v)),
            Some(v) => Err(format!("Expected {key} to be a JsonObject, was {v}")),
        }
    }
    /// A value that its own reader takes: `null` counts as nothing, as Gson never asks a reader about it.
    pub fn value_at(&self, key: &str) -> Option<&Json> {
        self.get(key).filter(|v| **v != Json::Null)
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Json::Null => f.write_str("null"),
            Json::Bool(b) => write!(f, "{b}"),
            Json::Number(n) => f.write_str(n),
            Json::String(s) => write!(f, "{s:?}"),
            Json::Array(items) => {
                f.write_str("[")?;
                for (i, item) in items.iter().enumerate() {
                    write!(f, "{}{item}", if i > 0 { "," } else { "" })?;
                }
                f.write_str("]")
            }
            Json::Object(entries) => {
                f.write_str("{")?;
                for (i, (key, value)) in entries.iter().enumerate() {
                    write!(f, "{}{key:?}:{value}", if i > 0 { "," } else { "" })?;
                }
                f.write_str("}")
            }
        }
    }
}

/// `Double.parseDouble`: spaces around it and a `d` or `f` behind it are fine, Rust's own words for infinity aren't.
pub fn parse_double(text: &str) -> Option<f64> {
    let text = text.trim_matches(|c: char| c <= ' ');
    let bare = text.trim_start_matches(['+', '-']);
    if text.len() - bare.len() > 1 {
        return None;
    }
    let sign = if text.starts_with('-') { -1.0 } else { 1.0 };
    match bare {
        "NaN" => return Some(f64::NAN),
        "Infinity" => return Some(sign * f64::INFINITY),
        _ => {}
    }
    let digits = bare.strip_suffix(['d', 'D', 'f', 'F']).unwrap_or(bare);
    if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        return parse_hex(hex).map(|v| sign * v);
    }
    if !digits.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return None;
    }
    digits.parse::<f64>().ok().map(|v| sign * v)
}

/// Java's numbers with base 16, such as `0x1.8p1` for 3. The `p` has to be there.
fn parse_hex(text: &str) -> Option<f64> {
    let (digits, power) = text.split_once(['p', 'P'])?;
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.len() + part.len() == 0 {
        return None;
    }
    let mut value = 0.0;
    for c in whole.chars().chain(part.chars()) {
        value = value * 16.0 + f64::from(c.to_digit(16)?);
    }
    Some(value * 2.0_f64.powi(power.parse::<i32>().ok()? - 4 * part.len() as i32))
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn error(&self, what: &str) -> String {
        let before = &self.s[..self.at.min(self.s.len())];
        let line = before.iter().filter(|b| **b == b'\n').count() + 1;
        let column = before.iter().rev().take_while(|b| **b != b'\n').count() + 1;
        format!("{what} at line {line} column {column}")
    }
    fn space(&mut self) {
        while self.s.get(self.at).is_some_and(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }
    fn next(&mut self) -> Result<u8> {
        self.space();
        self.s.get(self.at).copied().ok_or_else(|| self.error("End of input"))
    }
    fn value(&mut self) -> Result<Json> {
        // Gson stops at 255 levels too.
        if self.depth > 255 {
            return Err(self.error("Nesting limit 255 reached"));
        }
        match self.next()? {
            b'{' => {
                self.at += 1;
                self.depth += 1;
                let mut entries: Vec<(String, Json)> = Vec::new();
                if self.next()? == b'}' {
                    self.at += 1;
                } else {
                    loop {
                        if self.next()? != b'"' {
                            return Err(self.error("Expected name"));
                        }
                        let key = self.string()?;
                        if self.next()? != b':' {
                            return Err(self.error("Expected ':'"));
                        }
                        self.at += 1;
                        let value = self.value()?;
                        match entries.iter_mut().find(|(k, _)| *k == key) {
                            Some(entry) => entry.1 = value,
                            None => entries.push((key, value)),
                        }
                        let end = self.next()?;
                        self.at += 1;
                        match end {
                            b',' => {}
                            b'}' => break,
                            _ => return Err(self.error("Unterminated object")),
                        }
                    }
                }
                self.depth -= 1;
                Ok(Json::Object(entries))
            }
            b'[' => {
                self.at += 1;
                self.depth += 1;
                let mut items = Vec::new();
                if self.next()? == b']' {
                    self.at += 1;
                } else {
                    loop {
                        items.push(self.value()?);
                        let end = self.next()?;
                        self.at += 1;
                        match end {
                            b',' => {}
                            b']' => break,
                            _ => return Err(self.error("Unterminated array")),
                        }
                    }
                }
                self.depth -= 1;
                Ok(Json::Array(items))
            }
            b'"' => self.string().map(Json::String),
            _ => self.word(),
        }
    }
    fn word(&mut self) -> Result<Json> {
        let start = self.at;
        while self.s.get(self.at).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')) {
            self.at += 1;
        }
        let word = std::str::from_utf8(&self.s[start..self.at]).unwrap_or("");
        match word {
            "null" => return Ok(Json::Null),
            "true" => return Ok(Json::Bool(true)),
            "false" => return Ok(Json::Bool(false)),
            _ => {}
        }
        if is_number(word) {
            return Ok(Json::Number(word.to_owned()));
        }
        self.at = start;
        Err(self.error("Malformed JSON"))
    }
    fn string(&mut self) -> Result<String> {
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let b = *self.s.get(self.at).ok_or_else(|| self.error("Unterminated string"))?;
            self.at += 1;
            match b {
                b'"' => return String::from_utf8(out).map_err(|_| self.error("Not text")),
                b'\\' => {
                    let e = *self.s.get(self.at).ok_or_else(|| self.error("Unterminated escape sequence"))?;
                    self.at += 1;
                    match e {
                        b'"' | b'\\' | b'/' => out.push(e),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let mut code = u32::from(self.hex()?);
                            if (0xD800..0xDC00).contains(&code) && self.s.get(self.at..self.at + 2) == Some(b"\\u") {
                                self.at += 2;
                                let low = u32::from(self.hex()?);
                                code = 0x10000 + ((code - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            let ch = char::from_u32(code).unwrap_or('\u{FFFD}');
                            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        _ => return Err(self.error("Invalid escape sequence")),
                    }
                }
                0..0x20 => return Err(self.error("Unescaped control characters (\\u0000-\\u001F) are not allowed in strict mode")),
                _ => out.push(b),
            }
        }
    }
    fn hex(&mut self) -> Result<u16> {
        let digits = self.s.get(self.at..self.at + 4).and_then(|d| std::str::from_utf8(d).ok());
        let code = digits.filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|d| u16::from_str_radix(d, 16).ok());
        self.at += 4;
        code.ok_or_else(|| self.error("Malformed Unicode escape"))
    }
}

/// JSON's own rule for a number.
fn is_number(word: &str) -> bool {
    let rest = word.strip_prefix('-').unwrap_or(word);
    let whole = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if whole == 0 || (whole > 1 && rest.starts_with('0')) {
        return false;
    }
    let mut rest = &rest[whole..];
    if let Some(after) = rest.strip_prefix('.') {
        rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        if rest.len() == after.len() {
            return false;
        }
    }
    if let Some(after) = rest.strip_prefix(['e', 'E']) {
        let after = after.strip_prefix(['+', '-']).unwrap_or(after);
        return !after.is_empty() && after.bytes().all(|b| b.is_ascii_digit());
    }
    rest.is_empty()
}
