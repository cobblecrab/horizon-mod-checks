//! The config file, `config/charginggadgets-server.toml`. A world's own copy in its `serverconfig/` folder wins over it,
//! and a server's count for the players in it.
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use mod_api::PayloadCodec;
use toml_edit::Value;

use crate::config_file::{self, Checked, Verdict};

const MOST: &str = "general.chargerMaxEnergy";

/// The file as the original writes it the first time.
pub const DEFAULT_TEXT: &str = "\
#General settings
[general]
\t#Maximum power for the Charging Station
\t# Default: 1000000
\t# Range: > 0
\tchargerMaxEnergy = 1000000
";

/// What the server tells its players is the same.
#[derive(Clone, Copy, Debug, PartialEq, PayloadCodec)]
pub struct Settings {
    pub most: i32,
}

impl Settings {
    pub const DEFAULT: Self = Self { most: 1_000_000 };
}

/// Region threads read this while the config loader may be writing it.
static CURRENT: AtomicI32 = AtomicI32::new(Settings::DEFAULT.most);
/// Whether the players in the world still have to hear of a change.
static UNTOLD: AtomicBool = AtomicBool::new(false);

pub fn get() -> Settings {
    Settings { most: CURRENT.load(Ordering::Relaxed) }
}

pub fn set(settings: Settings) {
    CURRENT.store(settings.most, Ordering::Relaxed);
}

pub fn changed_while_playing() {
    UNTOLD.store(true, Ordering::Relaxed);
}

/// Whether there is something to tell the players. True once for each change.
pub fn to_tell() -> bool {
    UNTOLD.load(Ordering::Relaxed) && UNTOLD.swap(false, Ordering::Relaxed)
}

/// Reads the settings as the original does. A missing or unusable one becomes its default, and a number outside its
/// range the nearest end.
pub fn parse(text: &str) -> (Settings, Checked) {
    let checked = config_file::check(DEFAULT_TEXT, text, |_, value| judge(value));
    // Java's `Number.intValue`: what comes after the point goes, and "nan" is 0.
    let most = checked.get(MOST).and_then(number).map(|number| number as i32);
    (Settings { most: most.unwrap_or(Settings::DEFAULT.most) }, checked)
}

fn judge(value: &Value) -> Verdict {
    match number(value) {
        Some(number) if number < 0.0 => Verdict::Instead(0.into()),
        Some(number) if number > f64::from(i32::MAX) => Verdict::Instead(i64::from(i32::MAX).into()),
        Some(_) => Verdict::Right,
        None => Verdict::Useless,
    }
}

fn number(value: &Value) -> Option<f64> {
    value.as_float().or_else(|| value.as_integer().map(|whole| whole as f64))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// For the tests that change the setting, which is one for the whole game.
    pub fn alone() -> std::sync::MutexGuard<'static, ()> {
        static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ALONE.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn the_first_file_is_right_and_has_the_default() {
        let (settings, checked) = parse(DEFAULT_TEXT);
        assert_eq!((settings, checked.right), (Settings::DEFAULT, true));
        let (settings, checked) = parse("");
        assert_eq!((settings, checked.text.as_str()), (Settings::DEFAULT, DEFAULT_TEXT));
    }

    #[test]
    fn a_number_outside_its_range_moves_to_its_end() {
        for (found, most, right) in [
            ("0", 0, true),
            ("8.9", 8, true),
            ("nan", 0, true),
            ("2147483647", i32::MAX, true),
            ("2147483648", i32::MAX, false),
            ("-1", 0, false),
            ("\"5\"", 1_000_000, false),
        ] {
            let (settings, checked) = parse(&DEFAULT_TEXT.replace("y = 1000000", &format!("y = {found}")));
            assert_eq!((settings.most, checked.right), (most, right), "{found}");
        }
    }

    #[test]
    fn players_hear_of_a_change_once() {
        let _alone = alone();
        assert!(!to_tell());
        changed_while_playing();
        assert_eq!((to_tell(), to_tell()), (true, false));
    }
}
