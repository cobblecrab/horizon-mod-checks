//! Reads the settings file the way the original's Gson does when it is told to be lenient: comments, single quotes, names
//! without quotes and `=` for `:` are fine. Only what the settings need is kept.

#[derive(Debug, PartialEq)]
pub enum Value {
    Null,
    /// A yes or no, or a list or an object: none of these can be a setting.
    Other,
    /// Text or a number, as it is written.
    Text(String),
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

type Read<T> = Result<T, String>;

/// The names and values of the object in `text`, None when there is nothing in it.
pub fn object(text: &str) -> Read<Option<Vec<(String, Value)>>> {
    let mut reader = Reader { text: text.strip_prefix('\u{feff}').unwrap_or(text), at: 0 };
    let Some(first) = reader.next()? else { return Ok(None) };
    reader.at -= first.len_utf8();
    // Gson skips this line: some websites put it before their JSON.
    if reader.text[reader.at..].starts_with(")]}'\n") {
        reader.at += 5;
        let Some(first) = reader.next()? else { return Ok(None) };
        reader.at -= first.len_utf8();
    }
    let first = reader.peek();
    let mut found = None;
    if first == Some('{') {
        found = Some(reader.members(0)?);
    } else if reader.value(0)? != Value::Null {
        return Err("Expected BEGIN_OBJECT".into());
    }
    match reader.next()? {
        None => Ok(found),
        Some(_) => Err("JSON document was not fully consumed.".into()),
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
        // Gson has a limit too, and none of this is a setting.
        if depth > 255 {
            return self.wrong("Nesting limit 255 reached");
        }
        match self.next()? {
            None => self.wrong("End of input"),
            Some(quote @ ('"' | '\'')) => self.quoted(quote).map(Value::Text),
            Some('{') => {
                self.at -= 1;
                self.members(depth).map(|_| Value::Other)
            }
            Some('[') => self.list(depth).map(|()| Value::Other),
            Some(c) => {
                self.at -= c.len_utf8();
                let word = self.bare();
                Ok(match word.to_ascii_lowercase().as_str() {
                    "" => return self.wrong("Expected value"),
                    "null" => Value::Null,
                    "true" | "false" => Value::Other,
                    _ => Value::Text(word),
                })
            }
        }
    }

    fn list(&mut self, depth: usize) -> Read<()> {
        loop {
            // Nothing between two commas counts as null.
            match self.next()? {
                Some(']') => return Ok(()),
                Some(',' | ';') => continue,
                Some(c) => self.at -= c.len_utf8(),
                None => return self.wrong("End of input"),
            }
            self.value(depth + 1)?;
            match self.next()? {
                Some(']') => return Ok(()),
                Some(',' | ';') => {}
                _ => return self.wrong("Unterminated array"),
            }
        }
    }

    fn members(&mut self, depth: usize) -> Read<Vec<(String, Value)>> {
        self.at += 1;
        let mut members = Vec::new();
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
            members.push((name, self.value(depth + 1)?));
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

    fn text(it: &str) -> Value {
        Value::Text(it.into())
    }

    #[test]
    fn a_file_written_by_hand_is_read_as_gson_would() {
        let read = object("// mine\n{ 'a' = 1; b: OFF, /* no */ \"c\": [1,,{x:2}], d => null, e: True # yes\n}");
        let read = read.unwrap().unwrap();
        let names: Vec<_> = read.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c", "d", "e"]);
        let values: Vec<_> = read.into_iter().map(|(_, value)| value).collect();
        assert_eq!(values, [text("1"), text("OFF"), Value::Other, Value::Null, Value::Other]);
        assert_eq!(object(r#"{"a\u0041\n": "\"é"}"#).unwrap().unwrap(), [("aA\n".into(), text("\"é"))]);
    }

    #[test]
    fn an_empty_file_says_nothing() {
        assert_eq!(object(""), Ok(None));
        assert_eq!(object(" // nothing\n"), Ok(None));
        assert_eq!(object("null"), Ok(None));
        assert_eq!(object("{}"), Ok(Some(Vec::new())));
    }

    #[test]
    fn a_broken_file_is_an_error() {
        for broken in ["{", "{\"a\": 1,}", "{\"a\" 1}", "{\"a\": }", "[]", "5", "{} {}", "{\"a\": \"b}", "{a: 1 b: 2}", "é"] {
            assert!(object(broken).is_err(), "{broken}");
        }
    }
}
