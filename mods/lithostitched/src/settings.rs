//! The settings: `config/lithostitched.json`, the original's file. It's read once, when the game starts, and written again
//! right away, so that everything is in it.
use std::path::Path;
use std::sync::OnceLock;

use serde_json::{Map, Value};

use crate::json::Read;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub breaks_seed_parity: bool,
    pub log_debug_messages: bool,
    pub enable_debug_suite: bool,
}

pub const DEFAULT: Settings = Settings { breaks_seed_parity: true, log_debug_messages: false, enable_debug_suite: false };

static NOW: OnceLock<Settings> = OnceLock::new();

pub fn now() -> Settings {
    NOW.get().copied().unwrap_or(DEFAULT)
}

/// Whether the mod is turned on: only then does the game call it, and its settings are read.
pub fn on() -> bool {
    NOW.get().is_some()
}

impl Settings {
    /// The file as the original writes it.
    pub fn text(self) -> String {
        format!(
            "{{\n  // If disabled, some features will be turned off to prioritize parity with vanilla seeds. This includes \
             custom wood type shipwrecks and some optimizations to Jigsaw structures.\n  \"breaks_seed_parity\": {},\n  \
             \"enable_debug_suite\": {},\n  \"log_debug_messages\": {}\n}}",
            self.breaks_seed_parity, self.enable_debug_suite, self.log_debug_messages
        )
    }

    /// `None` when there's nothing to find settings in: then the original takes its own and leaves the file alone.
    fn of(file: &Value) -> Option<Self> {
        let file = file.as_object()?;
        // Something else than true or false counts as not there. In quotes they count too.
        let get = |key: &str, usual: bool| match file.get(key) {
            Some(Value::Bool(value)) => *value,
            Some(Value::String(text)) if text == "true" => true,
            Some(Value::String(text)) if text == "false" => false,
            _ => usual,
        };
        Some(Self {
            breaks_seed_parity: get("breaks_seed_parity", DEFAULT.breaks_seed_parity),
            log_debug_messages: get("log_debug_messages", DEFAULT.log_debug_messages),
            enable_debug_suite: get("enable_debug_suite", DEFAULT.enable_debug_suite),
        })
    }
}

/// Reads the settings and puts the whole file back. An error stops the game, as it does in the original.
pub fn load(folder: &Path) -> Read<Settings> {
    let path = folder.join("lithostitched.json");
    let settings = if path.is_file() {
        let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        Settings::of(&json5(&text)?)
    } else {
        Some(DEFAULT)
    };
    match settings {
        Some(settings) => {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            std::fs::write(&path, settings.text()).map_err(|error| error.to_string())?;
        }
        None => say!("[lithostitched] Couldn't load lithostitched:lithostitched config file, loading default config."),
    }
    let settings = settings.unwrap_or(DEFAULT);
    let _ = NOW.set(settings);
    Ok(settings)
}

/// JSON with comments, names without quotes and commas at the end. Numbers of kinds that JSON doesn't have become text:
/// there's no setting for which they'd count.
pub fn json5(text: &str) -> Read<Value> {
    let mut reader = Reader { rest: text.strip_prefix('\u{feff}').unwrap_or(text) };
    let value = reader.value()?;
    reader.skip()?;
    if reader.rest.is_empty() { Ok(value) } else { Err("Something is behind the end".into()) }
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn skip(&mut self) -> Read<()> {
        loop {
            self.rest = self.rest.trim_start_matches(|letter: char| letter.is_whitespace() || letter == '\u{feff}');
            if let Some(comment) = self.rest.strip_prefix("//") {
                self.rest = comment.find(['\n', '\r', '\u{2028}', '\u{2029}']).map_or("", |end| &comment[end..]);
            } else if let Some(comment) = self.rest.strip_prefix("/*") {
                let (_, rest) = comment.split_once("*/").ok_or("A comment has no end")?;
                self.rest = rest;
            } else {
                return Ok(());
            }
        }
    }

    fn next(&mut self) -> Read<char> {
        let letter = self.rest.chars().next().ok_or("The file ends too early")?;
        self.rest = &self.rest[letter.len_utf8()..];
        Ok(letter)
    }

    fn value(&mut self) -> Read<Value> {
        self.skip()?;
        match self.rest.chars().next() {
            Some('{') => {
                self.next()?;
                let mut fields = Map::new();
                loop {
                    self.skip()?;
                    if self.rest.starts_with('}') {
                        self.next()?;
                        return Ok(Value::Object(fields));
                    }
                    let name = if self.rest.starts_with(['"', '\'']) { self.string()? } else { self.word()? };
                    self.skip()?;
                    if self.next()? != ':' {
                        return Err(format!("No ':' after {name}"));
                    }
                    let value = self.value()?;
                    if fields.insert(name.clone(), value).is_some() {
                        return Err(format!("{name} is there twice"));
                    }
                    self.comma('}')?;
                }
            }
            Some('[') => {
                self.next()?;
                let mut list = Vec::new();
                loop {
                    self.skip()?;
                    if self.rest.starts_with(']') {
                        self.next()?;
                        return Ok(Value::Array(list));
                    }
                    list.push(self.value()?);
                    self.comma(']')?;
                }
            }
            Some('"' | '\'') => self.string().map(Value::String),
            _ => {
                let word = self.word()?;
                Ok(match word.as_str() {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    "null" => Value::Null,
                    // As a number, or else in words that no setting has.
                    _ if word.starts_with(|letter: char| letter.is_ascii_digit() || "+-.IN".contains(letter)) => {
                        serde_json::from_str(&word).unwrap_or(Value::String(format!("number {word}")))
                    }
                    _ => return Err(format!("Unknown word {word}")),
                })
            }
        }
    }

    fn comma(&mut self, end: char) -> Read<()> {
        self.skip()?;
        if self.rest.starts_with(',') {
            self.next()?;
        } else if !self.rest.starts_with(end) {
            return Err(format!("Neither ',' nor '{end}' after a value"));
        }
        Ok(())
    }

    fn word(&mut self) -> Read<String> {
        let end = self.rest.find(|letter: char| letter.is_whitespace() || ",:[]{}/\"'".contains(letter));
        let (word, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        self.rest = rest;
        if word.is_empty() { Err("Something is missing".into()) } else { Ok(word.to_owned()) }
    }

    fn string(&mut self) -> Read<String> {
        let quote = self.next()?;
        let mut text = String::new();
        loop {
            match self.next()? {
                letter if letter == quote => return Ok(text),
                '\n' | '\r' => return Err("A text goes over the end of its line".into()),
                '\\' => match self.next()? {
                    'n' => text.push('\n'),
                    't' => text.push('\t'),
                    'r' => text.push('\r'),
                    'b' => text.push('\u{8}'),
                    'f' => text.push('\u{c}'),
                    'v' => text.push('\u{b}'),
                    '0' => text.push('\0'),
                    '\r' => {
                        self.rest = self.rest.strip_prefix('\n').unwrap_or(self.rest);
                    }
                    '\n' | '\u{2028}' | '\u{2029}' => {}
                    code @ ('x' | 'u') => {
                        let length = if code == 'x' { 2 } else { 4 };
                        let digits = self.rest.get(..length).ok_or("A letter's number is too short")?;
                        let number = u32::from_str_radix(digits, 16).map_err(|error| error.to_string())?;
                        self.rest = &self.rest[length..];
                        text.push(char::from_u32(number).unwrap_or('\u{fffd}'));
                    }
                    other => text.push(other),
                },
                letter => text.push(letter),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// What a server with the original wrote.
    const WRITTEN: &str = "{\n  // If disabled, some features will be turned off to prioritize parity with vanilla seeds. This includes custom wood type shipwrecks and some optimizations to Jigsaw structures.\n  \"breaks_seed_parity\": true,\n  \"enable_debug_suite\": false,\n  \"log_debug_messages\": false\n}";

    #[test]
    fn the_file_is_the_originals() {
        assert_eq!(DEFAULT.text(), WRITTEN);
        assert_eq!(Settings::of(&json5(WRITTEN).unwrap()), Some(DEFAULT));
    }

    #[test]
    fn a_file_somebody_wrote() {
        let text = "/* mine */ {breaks_seed_parity: false, 'log_debug_messages': \"true\", enable_debug_suite: 1, more: [+0x1F, .5, NaN,],}";
        let wanted = Settings { breaks_seed_parity: false, log_debug_messages: true, enable_debug_suite: false };
        assert_eq!(Settings::of(&json5(text).unwrap()), Some(wanted));
        assert_eq!(json5(r#"{"a": 'x\u0041\x42\
y'}"#).unwrap(), json!({"a": "xABy"}));
        assert_eq!(Settings::of(&json5("[]").unwrap()), None);
        for broken in ["", "{", "{a}", "{a: yes}", "{a: 1 b: 2}", "{a: 1, a: 2}", "{} x", "{a: 'x}", "/* {}"] {
            assert!(json5(broken).is_err(), "{broken}");
        }
    }
}
