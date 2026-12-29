//! The config file, `config/getittogetherdrops-server.toml`. A world's own copy in its
//! `serverconfig/` folder wins over it.
use std::sync::RwLock;

use toml_edit::Value;

use crate::config_file::{self, Checked, Verdict};

pub const MIN_RADIUS: f64 = 0.5;
pub const MAX_RADIUS: f64 = 500.0;

/// The file as the original writes it the first time.
pub const DEFAULT_TEXT: &str = "\
#The radius (in blocks) that dropped items should check around them for other dropped items to combine with (\"0.5\" is vanilla behavior).
# Default: 2.0
# Range: 0.5 ~ 500.0
radius = 2.0
#Set to true if you want dropped items to also check above and below them, set to false if not (\"false\" is vanilla behavior).
checkY = true
";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub radius: f64,
    pub check_y: bool,
}

impl Settings {
    pub const DEFAULT: Self = Self {
        radius: 2.0,
        check_y: true,
    };
    pub const VANILLA: Self = Self {
        radius: MIN_RADIUS,
        check_y: false,
    };

    /// Nothing for the mod to do: the game already merges like this.
    pub fn is_vanilla(self) -> bool {
        self == Self::VANILLA
    }
}

/// Region threads read this while the config loader may be writing it.
static CURRENT: RwLock<Settings> = RwLock::new(Settings::DEFAULT);

pub fn get() -> Settings {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

pub fn set(settings: Settings) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = settings;
}

/// Reads the two settings, as the original does. A missing or unusable one becomes its default,
/// and a radius outside the range the nearest end. A radius that is no number at all ("nan")
/// stays one, and then nothing merges.
pub fn parse(text: &str) -> (Settings, Checked) {
    let checked = config_file::check(DEFAULT_TEXT, text, judge);
    let default = Settings::DEFAULT;
    let settings = Settings {
        radius: checked.get("radius").and_then(number).unwrap_or(default.radius),
        check_y: checked.get("checkY").and_then(switch).unwrap_or(default.check_y),
    };
    (settings, checked)
}

fn judge(setting: &str, value: &Value) -> Verdict {
    if setting == "checkY" {
        return switch(value).map_or(Verdict::Useless, |_| Verdict::Right);
    }
    match number(value) {
        Some(radius) if (MIN_RADIUS..=MAX_RADIUS).contains(&radius) => Verdict::Right,
        Some(radius) => Verdict::Instead(radius.clamp(MIN_RADIUS, MAX_RADIUS).into()),
        None => Verdict::Useless,
    }
}

fn number(value: &Value) -> Option<f64> {
    value.as_float().or_else(|| value.as_integer().map(|whole| whole as f64))
}

/// The original also lets "true" and "false" in quotes through as right, and then its game stops. Here they count (B15).
fn switch(value: &Value) -> Option<bool> {
    let word = || value.as_str()?.to_ascii_lowercase().parse().ok();
    value.as_bool().or_else(word)
}

/// `text` with its values set to `settings`. A value that is the same already stays as it was
/// written.
pub fn write(text: &str, settings: Settings) -> String {
    let (old, mut checked) = parse(text);
    if old.radius != settings.radius {
        checked.set("radius", settings.radius);
    }
    if old.check_y != settings.check_y {
        checked.set("checkY", settings.check_y);
    }
    checked.text
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// For the tests that change the settings, which are one for the whole game.
    pub fn alone() -> std::sync::MutexGuard<'static, ()> {
        static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ALONE.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn the_defaults_are_two_blocks_in_every_direction() {
        let (settings, checked) = parse(DEFAULT_TEXT);
        assert_eq!((settings, checked.right), (Settings::DEFAULT, true));
        assert_eq!((settings.radius, settings.check_y), (2.0, true));
        let (settings, checked) = parse("");
        assert_eq!((settings, checked.text.as_str()), (Settings::DEFAULT, DEFAULT_TEXT));
    }

    #[test]
    fn writing_changes_only_what_changed() {
        let settings = Settings { radius: 3.0, check_y: false };
        let text = DEFAULT_TEXT.replace("radius = 2.0", "radius = 3");
        let wanted = text.replace("checkY = true", "checkY = false");
        assert_eq!(write(&text, settings), wanted);
        assert_eq!(write("", settings), wanted.replace("= 3\n", "= 3.0\n"));
        assert_eq!(write(DEFAULT_TEXT, Settings::DEFAULT), DEFAULT_TEXT);
    }

    #[test]
    fn values_are_read_beside_comments() {
        let (settings, checked) = parse("radius=5 # wide\r\n checkY = false\r\nother = 1");
        assert_eq!((settings.radius, settings.check_y), (5.0, false));
        assert!(!checked.right);
    }

    #[test]
    fn a_radius_outside_the_range_moves_to_its_end() {
        for (found, radius) in [("0", "0.5"), ("9999", "500.0"), ("inf", "500.0"), ("-1", "0.5")] {
            let (settings, checked) = parse(&DEFAULT_TEXT.replace("= 2.0", &format!("= {found}")));
            assert_eq!(format!("{:?}", settings.radius), radius);
            let wanted = DEFAULT_TEXT.replace("= 2.0", &format!("= {radius}"));
            assert_eq!((checked.right, checked.text), (false, wanted));
        }
    }

    #[test]
    fn unusable_values_become_the_defaults() {
        for (quoted, read, stays) in [("False", false, true), ("true", true, true), ("no", true, false)] {
            let text = DEFAULT_TEXT.replace("checkY = true", &format!("checkY = \"{quoted}\""));
            let (settings, checked) = parse(&text);
            assert_eq!((settings.check_y, checked.text == text), (read, stays), "{quoted}");
        }
        assert_eq!(parse("radius = \"4.5\"\ncheckY = 1").0, Settings::DEFAULT);
        assert!(parse("radius = nan").0.radius.is_nan());
        // One word nobody can read and the whole file is lost.
        assert_eq!(parse("radius = far\ncheckY = false").0, Settings::DEFAULT);
    }
}
