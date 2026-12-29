//! The config file, `config/packingtape-server.toml`. A world's own copy in its `serverconfig/`
//! folder wins over it, and a server's count for the players in it.
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::PayloadCodec;
use toml_edit::Value;

use crate::config_file::{self, Checked, Verdict};

const USES: &str = "general.tape_roll_uses";
const PAPER: &str = "general.consume_paper";
const SIZE: &str = "general.max_storage_size";

/// The file as the original writes it the first time.
pub const DEFAULT_TEXT: &str = "\
[general]
\t#How many times the tape roll can be used before it breaks
\t# Default: 8
\t# Range: 0 ~ 2147483646
\ttape_roll_uses = 8
\t#Whether the tape roll consumes paper when used
\tconsume_paper = true
\t#How much space (in bytes) the packaged block contents can take up.
\t# Default: 1000000
\t# Range: > 0
\tmax_storage_size = 1000000
";

/// What the server tells its players is the same three.
#[derive(Clone, Copy, Debug, PartialEq, PayloadCodec)]
pub struct Settings {
    pub uses: i32,
    pub paper: bool,
    pub size: i32,
}

impl Settings {
    pub const DEFAULT: Self = Self { uses: 8, paper: true, size: 1_000_000 };
}

/// Region threads read this while the config loader may be writing it.
static CURRENT: RwLock<Settings> = RwLock::new(Settings::DEFAULT);
/// Whether the players in the world still have to hear of a change.
static UNTOLD: AtomicBool = AtomicBool::new(false);

pub fn get() -> Settings {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

pub fn set(settings: Settings) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = settings;
}

pub fn changed_while_playing() {
    UNTOLD.store(true, Ordering::Relaxed);
}

/// Whether there is something to tell the players. True once for each change.
pub fn to_tell() -> bool {
    UNTOLD.load(Ordering::Relaxed) && UNTOLD.swap(false, Ordering::Relaxed)
}

/// Reads the settings as the original does. A missing or unusable one becomes its default, and a
/// number outside its range the nearest end.
pub fn parse(text: &str) -> (Settings, Checked) {
    let checked = config_file::check(DEFAULT_TEXT, text, judge);
    let default = Settings::DEFAULT;
    // Java's `Number.intValue`: what comes after the point goes, and "nan" is 0.
    let whole = |path| checked.get(path).and_then(number).map(|number| number as i32);
    let settings = Settings {
        uses: whole(USES).unwrap_or(default.uses),
        paper: checked.get(PAPER).and_then(switch).unwrap_or(default.paper),
        size: whole(SIZE).unwrap_or(default.size),
    };
    (settings, checked)
}

fn judge(setting: &str, value: &Value) -> Verdict {
    let max = match setting {
        PAPER => return switch(value).map_or(Verdict::Useless, |_| Verdict::Right),
        USES => i32::MAX - 1,
        _ => i32::MAX,
    };
    match number(value) {
        Some(number) if number < 0.0 => Verdict::Instead(0.into()),
        Some(number) if number > f64::from(max) => Verdict::Instead(i64::from(max).into()),
        Some(_) => Verdict::Right,
        None => Verdict::Useless,
    }
}

fn number(value: &Value) -> Option<f64> {
    value.as_float().or_else(|| value.as_integer().map(|whole| whole as f64))
}

/// A yes or no, also in quotes.
fn switch(value: &Value) -> Option<bool> {
    let word = || value.as_str()?.to_ascii_lowercase().parse().ok();
    value.as_bool().or_else(word)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// For the tests that change the settings, which are one for the whole game.
    pub fn alone() -> std::sync::MutexGuard<'static, ()> {
        static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ALONE.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn with(line: &str, instead: &str) -> (Settings, Checked) {
        assert!(DEFAULT_TEXT.contains(line));
        parse(&DEFAULT_TEXT.replace(line, instead))
    }

    #[test]
    fn the_first_file_is_right_and_has_the_defaults() {
        let (settings, checked) = parse(DEFAULT_TEXT);
        assert_eq!((settings, checked.right), (Settings::DEFAULT, true));
        let (settings, checked) = parse("");
        assert_eq!((settings, checked.text.as_str()), (Settings::DEFAULT, DEFAULT_TEXT));
    }

    #[test]
    fn numbers_outside_their_range_move_to_its_end() {
        for (found, uses, right) in [
            ("0", 0, true),
            ("8.9", 8, true),
            ("nan", 0, true),
            ("2147483646", 2_147_483_646, true),
            ("2147483647", 2_147_483_646, false),
            ("-1", 0, false),
            ("\"5\"", 8, false),
        ] {
            let (settings, checked) = with("uses = 8", &format!("uses = {found}"));
            assert_eq!((settings.uses, checked.right), (uses, right), "{found}");
        }
        let (settings, checked) = with("size = 1000000", "size = 99999999999");
        assert_eq!((settings.size, checked.right), (i32::MAX, false));
        assert!(checked.text.contains("max_storage_size = 2147483647\n"));
        assert_eq!(with("size = 1000000", "size = 2147483647").0.size, i32::MAX);
    }

    /// The original lets `"false"` in quotes through as right, and then stops the game on it. Ours reads the word (map,
    /// D107). The file stays as it is, and anything else that isn't a yes or no goes back to the default.
    #[test]
    fn paper_in_quotes_counts() {
        for (found, paper, right) in [
            ("false", false, true),
            ("\"false\"", false, true),
            ("\"False\"", false, true),
            ("\"true\"", true, true),
            ("\"no\"", true, false),
            ("\"\"", true, false),
            ("0", true, false),
        ] {
            let (settings, checked) = with("paper = true", &format!("paper = {found}"));
            assert_eq!((settings, checked.right), (Settings { paper, ..Settings::DEFAULT }, right), "{found}");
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
