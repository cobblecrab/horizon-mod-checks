//! `config/transmog.json`: read once at the start and then written again, as the original does.
use std::sync::atomic::{AtomicI32, AtomicU8, Ordering};

use crate::gson::{self, Value};
use crate::looks::Where;

pub const FILE: &str = "transmog.json";

/// How much an item's tooltip tells about its look: the setting `tooltipDetailLevel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Detail {
    None,
    Minimal,
    #[default]
    Full,
}

/// What is in the file. None is a word the original doesn't know: Java then has nothing there at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub shown: Option<Where>,
    pub detail: Option<Detail>,
    /// How many seconds there are no looks after a fight.
    pub pause: i32,
}

pub const DEFAULT: Settings = Settings { shown: Some(Where::InWorld), detail: Some(Detail::Full), pause: 0 };
pub const PLACES: [(&str, Where); 3] =
    [("OFF", Where::Off), ("IN_WORLD", Where::InWorld), ("EVERYWHERE", Where::Everywhere)];
pub const DETAILS: [(&str, Detail); 3] =
    [("NONE", Detail::None), ("MINIMAL", Detail::Minimal), ("FULL", Detail::Full)];

fn named<T: Copy>(names: &[(&str, T)], value: &Value) -> Result<Option<T>, String> {
    match value {
        Value::Null => Ok(None),
        Value::Text(name) => Ok(names.iter().find(|(known, _)| known == name).map(|(_, it)| *it)),
        Value::Other => Err("Expected a string".into()),
    }
}

/// Gson takes `5.0` and `"5"` for a whole number too, and Java lets a number end in its kind: `5d`.
fn whole(text: &str) -> Option<i32> {
    if let Ok(number) = text.parse() {
        return Some(number);
    }
    let text = text.trim_matches(|c| c <= ' ');
    let digits = text.strip_suffix(['d', 'D', 'f', 'F']).filter(|rest| rest.ends_with(|c: char| c.is_ascii_digit() || c == '.'));
    let number: f64 = digits.unwrap_or(text).parse().ok()?;
    (f64::from(number as i32) == number).then_some(number as i32)
}

impl Settings {
    pub fn read(text: &str) -> Result<Self, String> {
        let mut read = DEFAULT;
        for (name, value) in gson::object(text)?.unwrap_or_default() {
            match name.as_str() {
                "renderOption" => read.shown = named(&PLACES, &value)?,
                "tooltipDetailLevel" => read.detail = named(&DETAILS, &value)?,
                "pvpDisableDuration" => match value {
                    Value::Null => {}
                    Value::Text(text) => read.pause = whole(&text).ok_or("Expected an int")?,
                    Value::Other => return Err("Expected an int".into()),
                },
                _ => {}
            }
        }
        Ok(read)
    }

    pub fn write(&self) -> String {
        fn name<T: PartialEq>(names: &[(&str, T)], value: Option<T>) -> String {
            let name = value.and_then(|value| names.iter().find(|(_, known)| *known == value));
            name.map_or("null".into(), |(name, _)| format!("\"{name}\""))
        }
        format!(
            "{{\n  \"renderOption\": {},\n  \"tooltipDetailLevel\": {},\n  \"pvpDisableDuration\": {}\n}}",
            name(&PLACES, self.shown),
            name(&DETAILS, self.detail),
            self.pause
        )
    }

    /// From now on these count.
    pub fn apply(&self) {
        crate::looks::set_where(self.shown);
        DETAIL.store(self.detail.map_or(UNKNOWN, |detail| detail as u8), Ordering::Relaxed);
        PAUSE.store(self.pause, Ordering::Relaxed);
    }

    pub fn now() -> Self {
        let detail = DETAIL.load(Ordering::Relaxed);
        Self {
            shown: crate::looks::shown_where(),
            detail: DETAILS.iter().map(|(_, it)| *it).find(|it| *it as u8 == detail),
            pause: PAUSE.load(Ordering::Relaxed),
        }
    }
}

const UNKNOWN: u8 = u8::MAX;
static DETAIL: AtomicU8 = AtomicU8::new(Detail::Full as u8);
static PAUSE: AtomicI32 = AtomicI32::new(0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_written_as_the_original_writes_it() {
        let text = "{\n  \"renderOption\": \"IN_WORLD\",\n  \"tooltipDetailLevel\": \"FULL\",\n  \"pvpDisableDuration\": 0\n}";
        assert_eq!(DEFAULT.write(), text);
        assert_eq!(Settings::read(text), Ok(DEFAULT));
    }

    #[test]
    fn what_is_left_out_stays_as_it_was() {
        let read = Settings::read("{\"pvpDisableDuration\": 30, \"other\": {}}").unwrap();
        assert_eq!(read, Settings { pause: 30, ..DEFAULT });
        assert_eq!(Settings::read("{pvpDisableDuration: null}"), Ok(DEFAULT));
        assert_eq!(Settings::read(""), Ok(DEFAULT));
    }

    #[test]
    fn a_word_it_does_not_know_leaves_nothing() {
        let read = Settings::read("{\"renderOption\": \"in_world\", \"tooltipDetailLevel\": null}").unwrap();
        assert_eq!(read, Settings { shown: None, detail: None, pause: 0 });
        assert!(read.write().starts_with("{\n  \"renderOption\": null,\n  \"tooltipDetailLevel\": null,"));
    }

    #[test]
    fn a_number_may_be_written_in_more_ways() {
        let pause = |text: &str| Settings::read(&format!("{{pvpDisableDuration: {text}}}")).map(|it| it.pause);
        assert_eq!([pause("5.0"), pause("\"7\""), pause("-3"), pause("1e2")], [Ok(5), Ok(7), Ok(-3), Ok(100)]);
        assert_eq!([pause("5d"), pause("\"6.0F\"")], [Ok(5), Ok(6)]);
        assert!(pause("5dd").is_err() && pause("d").is_err() && pause("5.5").is_err() && pause("true").is_err() && pause("x").is_err() && pause("99999999999").is_err());
    }

    #[test]
    fn yes_or_no_is_no_word() {
        assert!(Settings::read("{renderOption: true}").is_err());
    }
}
