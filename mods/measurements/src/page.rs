//! The mod's page in Options > Mods, in place of NeoForge's `ConfigurationScreen`. What a player picks goes to the settings file.
use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{ClientHost, ConfigPath, Registrar, SettingSpec};
use toml_edit::Value;

use crate::colours::Colour;
use crate::settings::{self, Settings};
use crate::{FILE, ID};

const LINES: &str = "line_color";
const TEXT: &str = "text_color";
const SIZE: &str = "text_size";
const WIDTH: &str = "line_width";
const FAR: &str = "line_width_max";

/// Whether the file was read since the page last showed what is in it.
static READ: AtomicBool = AtomicBool::new(false);

pub fn settings_read() {
    READ.store(true, Ordering::Relaxed);
}

pub fn register(registrar: &mut dyn Registrar) {
    let label = |name: &str| format!("{ID}.configuration.{name}");
    let default = Settings::default();
    let choice = |key, name, colour, for_numbers| SettingSpec::choice(key, label(name), Colour::words(for_numbers), place(colour, for_numbers)).tooltip(label(name) + ".tooltip");
    let range = |key, name, (least, most, step), start| SettingSpec::range(key, label(name), least, most, step, start).tooltip(label(name) + ".tooltip");
    for spec in [
        choice(LINES, "lineColor", default.line_colour, false),
        choice(TEXT, "textColor", default.text_colour, true),
        range(SIZE, "textSize", (0.01, 0.1, 0.001), default.text_size),
        range(WIDTH, "lineWidth", (1.0, 16.0, 0.1), default.line_width),
        range(FAR, "lineWidthMax", (1.0, 16.0, 1.0), f64::from(default.line_width_far)),
    ] {
        if let Err(error) = registrar.register_setting(spec) {
            say!("[{ID}] {error}");
        }
    }
}

fn place(colour: Colour, for_numbers: bool) -> usize {
    Colour::words(for_numbers).iter().position(|word| Colour::read(word, for_numbers) == Some(colour)).unwrap_or_default()
}

/// The page shows what the file says.
pub fn show(host: &mut dyn ClientHost) {
    if !READ.swap(false, Ordering::Relaxed) {
        return;
    }
    let now = settings::now();
    // The page can't show what isn't a number.
    let size = if now.text_size.is_nan() { Settings::default().text_size } else { now.text_size };
    let width = if now.line_width.is_nan() { Settings::default().line_width } else { now.line_width };
    for (key, value) in [
        (LINES, place(now.line_colour, false).to_string()),
        (TEXT, place(now.text_colour, true).to_string()),
        (SIZE, format!("{size:?}")),
        (WIDTH, format!("{width:?}")),
        (FAR, format!("{:?}", f64::from(now.line_width_far))),
    ] {
        if host.setting(ID, key).as_deref() != Some(&*value) {
            host.set_setting(ID, key, &value);
        }
    }
}

/// The setting's name in the file, and what the page has for it.
fn picked(key: &str, value: &str) -> Option<(&'static str, Value)> {
    let word = |for_numbers| Some(Value::from(*Colour::words(for_numbers).get(value.trim().parse::<usize>().ok()?)?));
    // The slider's sums leave numbers such as 2.3000000000000003.
    let number = || Some((value.trim().parse::<f64>().ok()? * 1000.0).round() / 1000.0);
    Some(match key {
        LINES => ("client.lineColor", word(false)?),
        TEXT => ("client.textColor", word(true)?),
        SIZE => ("client.textSize", number()?.into()),
        WIDTH => ("client.lineWidth", number()?.into()),
        FAR => ("client.lineWidthMax", (number()? as i64).into()),
        _ => return None,
    })
}

/// A player changed something on the page.
pub fn changed(host: &mut dyn ClientHost, key: &str) {
    let Some((name, value)) = host.setting(ID, key).and_then(|value| picked(key, &value)) else { return };
    let files = host.config_files();
    let Ok(file) = ConfigPath::new(FILE) else { return };
    let text = files.read(&file).ok().and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default();
    let text = settings::with(&text, name, value);
    settings::load(&text);
    if let Err(error) = files.write(&file, text.as_bytes()) {
        say!("[{ID}] config/{FILE} can't be written: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_player_picks_is_all_that_changes() {
        let after = |key, value| {
            let (name, value) = picked(key, value).unwrap();
            settings::with(settings::TEXT, name, value)
        };
        let with = |old: &str, new: &str| {
            assert!(settings::TEXT.contains(old));
            settings::TEXT.replace(old, new)
        };
        assert_eq!(after(LINES, "0"), with("lineColor = \"YELLOW\"", "lineColor = \"RANDOM\""));
        assert_eq!(after(TEXT, "1"), with("textColor = \"YELLOW\"", "textColor = \"XYZRGB\""));
        assert_eq!(after(SIZE, "0.053000000000000005"), with("textSize = 0.02", "textSize = 0.053"));
        assert_eq!(after(WIDTH, "3"), with("lineWidth = 2.0", "lineWidth = 3.0"));
        assert_eq!(after(FAR, "9.0"), with("lineWidthMax = 2", "lineWidthMax = 9"));
        assert!(picked(LINES, "17").is_none() && picked(TEXT, "17").is_some() && picked("other", "1").is_none());
    }

    /// What Java shows under the pointer: the notes in the file.
    fn note(name: &str) -> String {
        let mut lines = Vec::new();
        for line in settings::TEXT.lines().map(str::trim_start) {
            match line.strip_prefix('#') {
                Some(note) => lines.push(note),
                None if line.starts_with(&format!("{name} =")) => break,
                None => lines.clear(),
            }
        }
        lines.join("\n")
    }

    #[test]
    fn the_page_starts_as_the_file_does() {
        assert_eq!((place(Colour::DEFAULT, false), place(Colour::DEFAULT, true)), (5, 6));
        let words = include_str!("../assets/measurements/lang/en_us.json");
        for name in ["lineColor", "textColor", "textSize", "lineWidth", "lineWidthMax"] {
            let note = note(name).replace('\n', "\\n");
            assert!(note.starts_with("Set ") && words.contains(&format!("\"measurements.configuration.{name}.tooltip\": \"{note}\"")), "{name}");
        }
    }
}
