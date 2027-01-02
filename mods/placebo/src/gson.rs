//! Reads JSON the way Java's `JsonParser` does, which is lenient: comments, single quotes, names without quotes and `=` for `:` are
//! fine. From Transmog's `gson.rs`, which keeps only text.
use mod_api::serde_json::{Map, Number, Value};

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

type Read<T> = Result<T, String>;

/// `JsonParser.parseReader`.
pub fn read(text: &str) -> Read<Value> {
    let mut reader = Reader { text: text.strip_prefix('\u{feff}').unwrap_or(text), at: 0 };
    let Some(first) = reader.next()? else { return Ok(Value::Null) };
    reader.at -= first.len_utf8();
    // Gson skips this line: some websites put it before their JSON.
    if reader.text[reader.at..].starts_with(")]}'\n") {
        reader.at += 5;
    }
    let found = reader.value(0)?;
    match reader.next()? {
        None => Ok(found),
        Some(_) => Err("Did not consume the entire document.".into()),
    }
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn wrong<T>(&self, what: &str) -> Read<T> {
        let line = self.text[..self.at].matches('\n').count() + 1;
        Err(format!("{what} at line {line}"))
    }

    /// The next character that isn't space or part of a comment, None at the end.
    fn next(&mut self) -> Read<Option<char>> {
        while let Some(c) = self.peek() {
            let rest = &self.text[self.at..];
            if matches!(c, ' ' | '\t' | '\r' | '\n') {
                self.at += 1;
            } else if c == '#' || rest.starts_with("//") {
                self.at += rest.find(['\n', '\r']).unwrap_or(rest.len());
            } else if let Some(comment) = rest.strip_prefix("/*") {
                let Some(end) = comment.find("*/") else { return self.wrong("Unterminated comment") };
                self.at += end + 4;
            } else {
                self.at += c.len_utf8();
                return Ok(Some(c));
            }
        }
        Ok(None)
    }

    fn quoted(&mut self, quote: char) -> Read<String> {
        let mut read = String::new();
        loop {
            let Some(c) = self.peek() else { return self.wrong("Unterminated string") };
            self.at += c.len_utf8();
            if c == quote {
                return Ok(read);
            } else if c != '\\' {
                read.push(c);
                continue;
            }
            let Some(escape) = self.peek() else { return self.wrong("Unterminated escape sequence") };
            self.at += escape.len_utf8();
            read.push(match escape {
                'u' => {
                    let code = self.text.get(self.at..self.at + 4).and_then(|code| u32::from_str_radix(code, 16).ok());
                    let Some(code) = code else { return self.wrong("Malformed Unicode escape") };
                    self.at += 4;
                    char::from_u32(code).unwrap_or('\u{fffd}')
                }
                't' => '\t',
                'b' => '\u{8}',
                'n' => '\n',
                'r' => '\r',
                'f' => '\u{c}',
                '\n' | '\'' | '"' | '\\' | '/' => escape,
                _ => return self.wrong("Invalid escape sequence"),
            });
        }
    }

    /// A name or a value without quotes, empty when none can start here.
    fn bare(&mut self) -> String {
        const ENDS: [char; 16] =
            ['/', '\\', ';', '#', '=', '{', '}', '[', ']', ':', ',', ' ', '\t', '\u{c}', '\r', '\n'];
        let rest = &self.text[self.at..];
        let word = &rest[..rest.find(ENDS).unwrap_or(rest.len())];
        self.at += word.len();
        word.to_owned()
    }

    fn value(&mut self, depth: usize) -> Read<Value> {
        // Gson has a limit too.
        if depth > 255 {
            return self.wrong("Nesting limit 255 reached");
        }
        match self.next()? {
            None => self.wrong("End of input"),
            Some(quote @ ('"' | '\'')) => self.quoted(quote).map(Value::String),
            Some('{') => {
                self.at -= 1;
                self.members(depth).map(Value::Object)
            }
            Some('[') => self.list(depth).map(Value::Array),
            Some(c) => {
                self.at -= c.len_utf8();
                let word = self.bare();
                Ok(match word.to_ascii_lowercase().as_str() {
                    "" => return self.wrong("Expected value"),
                    "null" => Value::Null,
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    _ => word.parse::<Number>().map_or(Value::String(word), Value::Number),
                })
            }
        }
    }

    fn list(&mut self, depth: usize) -> Read<Vec<Value>> {
        let mut list = Vec::new();
        loop {
            // Nothing between two commas counts as null.
            match self.next()? {
                Some(']') => return Ok(list),
                Some(',' | ';') => {
                    list.push(Value::Null);
                    continue;
                }
                Some(c) => self.at -= c.len_utf8(),
                None => return self.wrong("End of input"),
            }
            list.push(self.value(depth + 1)?);
            match self.next()? {
                Some(']') => return Ok(list),
                Some(',' | ';') => {}
                _ => return self.wrong("Unterminated array"),
            }
        }
    }

    fn members(&mut self, depth: usize) -> Read<Map<String, Value>> {
        self.at += 1;
        let mut members = Map::new();
        loop {
            let name = match self.next()? {
                Some('}') if members.is_empty() => return Ok(members),
                Some(quote @ ('"' | '\'')) => self.quoted(quote)?,
                Some(c) => {
                    self.at -= c.len_utf8();
                    let name = self.bare();
                    if name.is_empty() {
                        return self.wrong("Expected name");
                    }
                    name
                }
                None => return self.wrong("End of input"),
            };
            match self.next()? {
                Some(':') => {}
                Some('=') => self.at += usize::from(self.peek() == Some('>')),
                _ => return self.wrong("Expected ':'"),
            }
            let value = self.value(depth + 1)?;
            members.insert(name, value);
            match self.next()? {
                Some('}') => return Ok(members),
                Some(',' | ';') => {}
                _ => return self.wrong("Unterminated object"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json::json;

    #[test]
    fn what_gson_forgives() {
        assert_eq!(read("{'a': 1, b = \"x\", // no\n \"c\": [1.5, true, null, word,]}"), Ok(json!({"a": 1, "b": "x", "c": [1.5, true, null, "word"]})));
        assert!(read("{\"a\": 1").is_err());
        assert!(read("{} {}").is_err());
        assert_eq!(read(""), Ok(Value::Null));
    }
}
