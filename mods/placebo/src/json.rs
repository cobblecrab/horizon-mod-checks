//! JSON as Java's Gson writes it: with four spaces, its own way of writing numbers, and a few signs that it never writes as they are.
use mod_api::serde_json::{Number, Value};

/// JSON with its fields in the order they get written.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Plain(Value),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl From<Value> for Json {
    fn from(value: Value) -> Self {
        match value {
            Value::Array(list) => Self::List(list.into_iter().map(Self::from).collect()),
            Value::Object(fields) => Self::Object(fields.into_iter().map(|(key, value)| (key, value.into())).collect()),
            other => Self::Plain(other),
        }
    }
}

impl Json {
    /// `JsonWriter` with an indent of four spaces.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.write(0, &mut out);
        out
    }

    fn write(&self, depth: usize, out: &mut String) {
        let line = |depth: usize, out: &mut String| {
            out.push('\n');
            out.extend(std::iter::repeat_n("    ", depth));
        };
        match self {
            Self::Plain(Value::Number(number)) => out.push_str(&java_number(number)),
            Self::Plain(Value::String(text)) => quote(text, out),
            Self::Plain(other) => out.push_str(&other.to_string()),
            Self::List(list) if list.is_empty() => out.push_str("[]"),
            Self::Object(fields) if fields.is_empty() => out.push_str("{}"),
            Self::List(list) => {
                out.push('[');
                for (place, one) in list.iter().enumerate() {
                    if place > 0 {
                        out.push(',');
                    }
                    line(depth + 1, out);
                    one.write(depth + 1, out);
                }
                line(depth, out);
                out.push(']');
            }
            Self::Object(fields) => {
                out.push('{');
                for (place, (key, value)) in fields.iter().enumerate() {
                    if place > 0 {
                        out.push(',');
                    }
                    line(depth + 1, out);
                    quote(key, out);
                    out.push_str(": ");
                    value.write(depth + 1, out);
                }
                line(depth, out);
                out.push('}');
            }
        }
    }
}

/// Gson is careful with signs that mean something in a web page.
fn quote(text: &str, out: &mut String) {
    out.push('"');
    for sign in text.chars() {
        match sign {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '<' | '>' | '&' | '=' | '\'' | '\u{2028}' | '\u{2029}' | '\0'..='\u{1f}' => {
                out.push_str(&format!("\\u{:04x}", u32::from(sign)));
            }
            _ => out.push(sign),
        }
    }
    out.push('"');
}

fn java_number(number: &Number) -> String {
    match number.as_f64() {
        Some(value) if number.is_f64() => java_double(value),
        _ => number.to_string(),
    }
}

/// `Double.toString`, and `Float.toString` for a number that came from one.
pub fn java_double(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if value == 0.0 || (1e-3..1e7).contains(&value.abs()) {
        return format!("{value:?}");
    }
    let text = format!("{value:e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let point = if digits.contains('.') { "" } else { ".0" };
    format!("{digits}{point}E{power}")
}

/// `Float.toString`.
pub fn java_float(value: f32) -> String {
    // The shortest digits that give this float back, read as a double.
    java_double(value.to_string().parse().unwrap_or_else(|_| f64::from(value)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json::json;

    #[test]
    fn numbers_and_signs_look_like_javas() {
        let all = json!([3.0, 3, 0.1, 0.0001, 12345678.0, 1e10, -0.5, "a'b=<c>", []]);
        let text = Json::from(all).pretty();
        let lines: Vec<&str> = text.lines().map(|line| line.trim().trim_end_matches(',')).collect();
        assert_eq!(lines[1..10], ["3.0", "3", "0.1", "1.0E-4", "1.2345678E7", "1.0E10", "-0.5", "\"a\\u0027b\\u003d\\u003cc\\u003e\"", "[]"]);
        assert_eq!(java_float(0.1), "0.1");
        assert_eq!(java_float(1e-5), "1.0E-5");
    }
}
