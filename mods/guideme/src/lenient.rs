//! JSON as `JsonParser.parseReader` of Gson 2.13 reads it: with notes, single quotes, words without quotes and more.
use mod_api::serde_json::{self, Map, Value};

/// Gson stops when one more is open.
const DEEPEST: usize = 255;

pub fn read(file: &[u8]) -> Result<Value, String> {
    let text = String::from_utf8_lossy(file);
    let mut reader = Reader {
        signs: text
            .strip_prefix('\u{feff}')
            .unwrap_or(&text)
            .chars()
            .collect(),
        at: 0,
    };
    if reader.next()?.is_none() {
        return Ok(Value::Null);
    }
    reader.at -= 1;
    // Some websites put this in front, so that a browser doesn't run the file.
    if reader.signs[reader.at..].starts_with(&[')', ']', '}', '\'', '\n']) {
        reader.at += 5;
    }
    let Some(sign) = reader.next()? else {
        return Ok(Value::Null);
    };
    let value = reader.value(sign, 0)?;
    // Behind the value Gson is strict again, and behind a null it doesn't look.
    let space = |sign: &char| matches!(sign, '\n' | ' ' | '\r' | '\t');
    if value.is_null() || reader.signs[reader.at..].iter().all(space) {
        Ok(value)
    } else {
        Err("Did not consume the entire document.".to_owned())
    }
}

struct Reader {
    signs: Vec<char>,
    at: usize,
}

impl Reader {
    fn wrong<T>(&self, what: &str) -> Result<T, String> {
        let before = &self.signs[..self.at.min(self.signs.len())];
        let line = 1 + before.iter().filter(|sign| **sign == '\n').count();
        let column = 1 + before
            .iter()
            .rev()
            .take_while(|sign| **sign != '\n')
            .count();
        Err(format!("{what} at line {line} column {column}"))
    }

    /// `nextNonWhitespace`: steps over spaces and notes, and takes the sign behind them.
    fn next(&mut self) -> Result<Option<char>, String> {
        while let Some(sign) = self.signs.get(self.at).copied() {
            self.at += 1;
            match (sign, self.signs.get(self.at)) {
                ('\n' | ' ' | '\r' | '\t', _) => {}
                ('#', _) | ('/', Some('/')) => self.line(),
                ('/', Some('*')) => {
                    self.at += 1;
                    let rest = &self.signs[self.at..];
                    let Some(end) = rest.windows(2).position(|two| two == ['*', '/']) else {
                        return self.wrong("Unterminated comment");
                    };
                    self.at += end + 2;
                }
                _ => return Ok(Some(sign)),
            }
        }
        Ok(None)
    }

    fn line(&mut self) {
        while let Some(sign) = self.signs.get(self.at) {
            self.at += 1;
            if matches!(sign, '\n' | '\r') {
                break;
            }
        }
    }

    fn some(&mut self) -> Result<char, String> {
        match self.next()? {
            Some(sign) => Ok(sign),
            None => self.wrong("End of input"),
        }
    }

    /// The value that starts with `sign`, which was taken already.
    fn value(&mut self, sign: char, depth: usize) -> Result<Value, String> {
        match sign {
            '[' | '{' if depth == DEEPEST => self.wrong("Nesting limit 255 reached"),
            '[' => self.list(depth + 1),
            '{' => self.object(depth + 1),
            '"' | '\'' => self.quoted(sign).map(Value::String),
            _ => {
                self.at -= 1;
                let word = self.word();
                if word.is_empty() {
                    return self.wrong("Expected value");
                }
                Ok(match &*word.to_ascii_lowercase() {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    "null" => Value::Null,
                    // Whatever isn't a number by the rules of JSON is a text.
                    _ => match serde_json::from_str(&word) {
                        Ok(number @ Value::Number(_)) => number,
                        _ => Value::String(word),
                    },
                })
            }
        }
    }

    fn list(&mut self, depth: usize) -> Result<Value, String> {
        let mut list = Vec::new();
        let mut sign = self.some()?;
        if sign == ']' {
            return Ok(Value::Array(list));
        }
        loop {
            // Nothing between two commas, or behind the last one, counts as null.
            let nothing = matches!(sign, ']' | ',' | ';');
            if nothing {
                self.at -= 1;
                list.push(Value::Null);
            } else {
                list.push(self.value(sign, depth)?);
            }
            match self.some()? {
                ']' => return Ok(Value::Array(list)),
                ',' | ';' => {}
                _ => return self.wrong("Unterminated array"),
            }
            sign = self.some()?;
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, String> {
        let mut object = Map::new();
        let mut sign = self.some()?;
        if sign == '}' {
            return Ok(Value::Object(object));
        }
        loop {
            let name = match sign {
                '"' | '\'' => self.quoted(sign)?,
                _ => {
                    self.at -= 1;
                    let word = self.word();
                    if word.is_empty() {
                        return self.wrong("Expected name");
                    }
                    word
                }
            };
            match self.some()? {
                ':' => {}
                '=' => {
                    if self.signs.get(self.at) == Some(&'>') {
                        self.at += 1;
                    }
                }
                _ => return self.wrong("Expected ':'"),
            }
            let sign_of_value = self.some()?;
            let value = self.value(sign_of_value, depth)?;
            object.insert(name, value);
            match self.some()? {
                '}' => return Ok(Value::Object(object)),
                ',' | ';' => {}
                _ => return self.wrong("Unterminated object"),
            }
            sign = self.some()?;
        }
    }

    /// `nextUnquotedValue`.
    fn word(&mut self) -> String {
        let ends = |sign: &char| "/\\;#={}[]:, \t\u{c}\r\n".contains(*sign);
        let rest = &self.signs[self.at..];
        let length = rest.iter().position(ends).unwrap_or(rest.len());
        let word = rest[..length].iter().collect();
        self.at += length;
        word
    }

    /// `nextQuotedValue`.
    fn quoted(&mut self, quote: char) -> Result<String, String> {
        let mut read = Vec::new();
        loop {
            let Some(sign) = self.signs.get(self.at).copied() else {
                return self.wrong("Unterminated string");
            };
            self.at += 1;
            if sign == quote {
                return Ok(String::from_utf16_lossy(&read));
            }
            let meant = if sign == '\\' {
                self.escaped()?
            } else {
                Some(sign)
            };
            match meant {
                Some(sign) => read.extend_from_slice(sign.encode_utf16(&mut [0; 2])),
                None => read.push(self.unit()?),
            }
        }
    }

    /// The sign meant by the one behind a `\`. None for `\u`.
    fn escaped(&mut self) -> Result<Option<char>, String> {
        let Some(sign) = self.signs.get(self.at).copied() else {
            return self.wrong("Unterminated escape sequence");
        };
        self.at += 1;
        Ok(Some(match sign {
            'u' => return Ok(None),
            't' => '\t',
            'b' => '\u{8}',
            'n' => '\n',
            'r' => '\r',
            'f' => '\u{c}',
            '\n' | '\'' | '"' | '\\' | '/' => sign,
            _ => return self.wrong("Invalid escape sequence"),
        }))
    }

    fn unit(&mut self) -> Result<u16, String> {
        let mut unit = 0;
        for _ in 0..4 {
            let digit = self.signs.get(self.at).and_then(|sign| sign.to_digit(16));
            let Some(digit) = digit else {
                return self.wrong("Malformed Unicode escape");
            };
            unit = unit * 16 + digit as u16;
            self.at += 1;
        }
        Ok(unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_than_json_allows() {
        for (text, json) in [
            (
                "{a: 'b', // c\n\"d\" = 1; e => TRUE}",
                r#"{"a":"b","d":1,"e":true}"#,
            ),
            ("[1,,2,]", "[1,null,2,null]"),
            ("# x\n/* y */ [01, 1.50, NaN]", r#"["01",1.5,"NaN"]"#),
            ("", "null"),
            (")]}'\n{}", "{}"),
        ] {
            assert_eq!(read(text.as_bytes()).unwrap().to_string(), json, "{text}");
        }
        for text in ["{", "{a:1,}", "{} x", "[1 2]", "\"\\q\"", "/* a", "{a}"] {
            assert!(read(text.as_bytes()).is_err(), "{text}");
        }
    }

    /// Answers of Gson itself, one JSON text and what it read in each line: `tools/guideme/Json.java`.
    #[test]
    fn as_gson_reads() {
        let Ok(path) = std::env::var("GUIDEME_JSON") else {
            return;
        };
        let text = std::fs::read_to_string(path).unwrap();
        let mut count = 0;
        for line in text.lines() {
            let case: Vec<Option<String>> = serde_json::from_str(line).unwrap();
            let typed = case[0].as_deref().unwrap();
            let java = case[1]
                .as_deref()
                .map(|java| serde_json::from_str::<Value>(java).unwrap());
            count += 1;
            assert_eq!(read(typed.as_bytes()).ok(), java, "{typed:?}");
        }
        assert!(count > 0);
    }
}
