//! The settings: `config/measurements-client.toml`, the original's file.
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use toml_edit::Value;

use crate::colours::Colour;
use crate::config_file::{self, Checked, Verdict};

/// The file as the original writes it the first time.
pub const TEXT: &str = include_str!("client.toml");

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub line_colour: Colour,
    pub text_colour: Colour,
    pub text_size: f64,
    pub line_width: f64,
    pub line_width_far: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { line_colour: Colour::DEFAULT, text_colour: Colour::DEFAULT, text_size: 0.02, line_width: 2.0, line_width_far: 2 }
    }
}

static NOW: LazyLock<RwLock<Arc<Settings>>> = LazyLock::new(RwLock::default);

pub fn now() -> Arc<Settings> {
    NOW.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Takes what the settings file says, and gives back the file as it should be.
pub fn load(text: &str) -> Checked {
    let (settings, checked) = parse(text);
    *NOW.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(settings);
    checked
}

/// The file with another value for one setting.
pub fn with(text: &str, path: &str, value: Value) -> String {
    let mut checked = config_file::check(TEXT, text, judge);
    checked.set(path, value);
    checked.text
}

fn number(value: &Value) -> Option<f64> {
    value.as_float().or_else(|| value.as_integer().map(|whole| whole as f64))
}

fn judge(path: &str, value: &Value) -> Verdict {
    let (low, high): (Value, Value) = match path {
        "client.textSize" => (0.01.into(), 0.1.into()),
        "client.lineWidth" => (1.0.into(), 16.0.into()),
        "client.lineWidthMax" => (1.into(), 16.into()),
        _ => {
            let known = value.as_str().and_then(|word| Colour::read(word, path == "client.textColor"));
            return if known.is_some() { Verdict::Right } else { Verdict::Useless };
        }
    };
    let (Some(least), Some(most)) = (number(&low), number(&high)) else { return Verdict::Useless };
    match number(value) {
        None => Verdict::Useless,
        Some(number) if (least..=most).contains(&number) => Verdict::Right,
        // What isn't a number at all stays, and is wrong each time.
        Some(number) if number.is_nan() => Verdict::Instead(value.clone()),
        Some(number) => Verdict::Instead(if number < least { low } else { high }),
    }
}

fn parse(text: &str) -> (Settings, Checked) {
    let checked = config_file::check(TEXT, text, judge);
    let colour = |name, for_numbers| {
        let word = checked.get(name).and_then(Value::as_str);
        word.and_then(|word| Colour::read(word, for_numbers)).unwrap_or(Colour::DEFAULT)
    };
    let size = |name| checked.get(name).and_then(number).unwrap_or_default();
    let settings = Settings {
        line_colour: colour("client.lineColor", false),
        text_colour: colour("client.textColor", true),
        text_size: size("client.textSize"),
        line_width: size("client.lineWidth"),
        // Java cuts off what is behind the point.
        line_width_far: size("client.lineWidthMax") as i32,
    };
    (settings, checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_file_holds_the_originals_defaults() {
        let (settings, checked) = parse(TEXT);
        assert!(checked.right);
        assert_eq!(settings, Settings::default());
        // An empty file gets the text written anew, which has to be the original's.
        assert_eq!(parse("").1.text, TEXT);
    }

    #[test]
    fn every_setting_is_read() {
        let mut text = TEXT.to_owned();
        for (old, new) in [
            ("lineColor = \"YELLOW\"", "lineColor = \"random\""),
            ("textColor = \"YELLOW\"", "textColor = \"xyzrgb\""),
            ("textSize = 0.02", "textSize = 0.05"),
            ("lineWidth = 2.0", "lineWidth = 7"),
            ("lineWidthMax = 2", "lineWidthMax = 9.9"),
        ] {
            assert!(text.contains(old));
            text = text.replace(old, new);
        }
        let (settings, checked) = parse(&text);
        assert!(checked.right && checked.text == text);
        let wanted = Settings { line_colour: Colour::Random, text_colour: Colour::Xyzrgb, text_size: 0.05, line_width: 7.0, line_width_far: 9 };
        assert_eq!(settings, wanted);
    }
}
