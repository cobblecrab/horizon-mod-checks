//! The mod's page in Options > Mods. The game keeps what a player picks there, but tells only
//! mods every player needs about it. So the server looks for itself: what the page last showed is
//! remembered, and a kept value that differs from it is the player's.
//!
//! While configs load, a mod may only read what is kept and use its config files. So the page
//! itself is changed in the server's tick.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{ConfigFiles, ConfigPath};

use crate::settings::{self, MAX_RADIUS, MIN_RADIUS, Settings};
use crate::{MOD_ID, config_path};

pub const RADIUS: &str = "radius";
pub const CHECK_Y: &str = "check_y";
/// How far one press of an arrow key moves the slider.
pub const STEP: f64 = 0.1;

/// What the page last showed, kept in a file because the page can be changed with no world open.
static SHOWN: Mutex<Option<Settings>> = Mutex::new(None);
/// Whether the settings were read since the page was last shown them.
static STALE: AtomicBool = AtomicBool::new(false);

fn shown_path() -> Option<ConfigPath> {
    ConfigPath::new(&format!("{MOD_ID}/shown.toml")).ok()
}

pub fn read(files: &dyn ConfigFiles, path: Option<ConfigPath>) -> Option<String> {
    String::from_utf8(files.read(&path?).ok()?).ok()
}

pub fn write(files: &dyn ConfigFiles, path: Option<ConfigPath>, text: &str) {
    if let Some(Err(error)) = path.map(|path| files.write(&path, text.as_bytes())) {
        eprintln!("[{MOD_ID}] couldn't save the settings: {error}");
    }
}

/// The settings were read: the page has to show them.
pub fn settings_read() {
    STALE.store(true, Ordering::Relaxed);
}

pub fn is_stale() -> bool {
    STALE.load(Ordering::Relaxed)
}

/// Brings the page and the config file together. A player's change goes first: the game then
/// reads the file again, which makes the page stale once more. `keep` puts a value on the page.
pub fn update(
    files: &dyn ConfigFiles,
    kept: impl Fn(&str) -> Option<String>,
    keep: impl Fn(&str, &str),
) {
    let stale = STALE.swap(false, Ordering::Relaxed);
    if !save_changes(files, kept) && stale {
        let now = settings::get();
        keep(RADIUS, &now.radius.to_string());
        keep(CHECK_Y, &now.check_y.to_string());
        remember(now, files);
    }
}

fn remember(now: Settings, files: &dyn ConfigFiles) {
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    if *shown != Some(now) {
        *shown = Some(now);
        let text = format!(
            "# What the settings page last showed. The settings are in {MOD_ID}-server.toml.\n\
             radius = {:?}\ncheckY = {}\n",
            now.radius, now.check_y
        );
        write(files, shown_path(), &text);
    }
}

/// Puts what the player changed on the page into the config file, and leaves the other setting
/// there as it is. `kept` gives the page's values. Says whether anything had changed.
pub fn save_changes(files: &dyn ConfigFiles, kept: impl Fn(&str) -> Option<String>) -> bool {
    let known = *SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(shown) = known.or_else(|| Some(settings::parse(&read(files, shown_path())?).0)) else {
        return false;
    };
    let radius = kept(RADIUS)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|radius| (MIN_RADIUS..=MAX_RADIUS).contains(radius) && *radius != shown.radius);
    let check_y = kept(CHECK_Y)
        .and_then(|value| value.trim().parse::<bool>().ok())
        .filter(|check_y| *check_y != shown.check_y);
    if radius.is_none() && check_y.is_none() {
        return false;
    }
    let text = read(files, config_path()).unwrap_or_else(|| settings::DEFAULT_TEXT.to_owned());
    let old = settings::parse(&text).0;
    let now = Settings {
        // The slider's sums leave values such as 2.3000000000000003.
        radius: radius.map_or(old.radius, |radius| (radius * 1000.0).round() / 1000.0),
        check_y: check_y.unwrap_or(old.check_y),
    };
    write(files, config_path(), &settings::write(&text, now));
    let seen = Settings {
        radius: radius.unwrap_or(shown.radius),
        check_y: check_y.unwrap_or(shown.check_y),
    };
    remember(seen, files);
    true
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use mod_api::{ConfigEntry, ConfigFileError, ConfigStat};
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    pub struct Files(Mutex<HashMap<String, Vec<u8>>>);

    impl ConfigFiles for Files {
        fn read(&self, file: &ConfigPath) -> Result<Vec<u8>, ConfigFileError> {
            let files = self.0.lock().unwrap();
            files
                .get(file.as_str())
                .cloned()
                .ok_or(ConfigFileError::NotFound)
        }
        fn write(&self, file: &ConfigPath, bytes: &[u8]) -> Result<(), ConfigFileError> {
            self.0
                .lock()
                .unwrap()
                .insert(file.as_str().to_owned(), bytes.to_vec());
            Ok(())
        }
        fn list(
            &self,
            _: &ConfigPath,
            _: Option<&str>,
            _: u32,
        ) -> Result<Vec<ConfigEntry>, ConfigFileError> {
            Ok(vec![])
        }
        fn stat(&self, _: &ConfigPath) -> Result<Option<ConfigStat>, ConfigFileError> {
            Ok(None)
        }
        fn delete(&self, _: &ConfigPath) -> Result<(), ConfigFileError> {
            Ok(())
        }
    }

    /// One test, since what the page showed is one for the whole game.
    #[test]
    fn the_page_changes_only_what_the_player_changed() {
        let _alone = settings::tests::alone();
        let files = Files::default();
        let page = RefCell::new(HashMap::<String, String>::new());
        let kept = |key: &str| page.borrow().get(key).cloned();
        let keep = |key: &str, value: &str| {
            page.borrow_mut().insert(key.to_owned(), value.to_owned());
        };
        let file = || settings::parse(&read(&files, config_path()).unwrap()).0;
        let forget = || *SHOWN.lock().unwrap() = None;
        let of = |radius, check_y| Settings { radius, check_y };
        let read_as = |now| {
            settings::set(now);
            settings_read();
        };

        // Nothing was ever shown: a value found there isn't a change.
        forget();
        keep(RADIUS, "9");
        assert!(!save_changes(&files, kept));

        // A world with its own copy uses 10; the file says 2.
        write(&files, config_path(), settings::DEFAULT_TEXT);
        read_as(of(10.0, true));
        update(&files, kept, keep);
        assert_eq!(kept(RADIUS).as_deref(), Some("10"));
        assert!(!save_changes(&files, kept), "showing isn't a change");
        keep(CHECK_Y, "false");
        update(&files, kept, keep);
        assert_eq!(file(), of(2.0, false), "the radius stays");
        assert!(!save_changes(&files, kept), "saved once");

        // Changed again just as the game reads the last change: the newer one stays.
        read_as(of(2.0, false));
        keep(RADIUS, "4.5");
        update(&files, kept, keep);
        assert_eq!(kept(RADIUS).as_deref(), Some("4.5"));
        assert_eq!(file(), of(4.5, false));
        assert!(!is_stale());

        // Changed at the title screen, then the game was closed and opened again.
        keep(RADIUS, "2.3000000000000003");
        forget();
        assert!(save_changes(&files, kept));
        assert_eq!(file(), of(2.3, false));
        assert!(!save_changes(&files, kept));
        forget();
        assert!(!save_changes(&files, kept));

        // Nonsense isn't taken over.
        keep(RADIUS, "NaN");
        keep(CHECK_Y, "maybe");
        assert!(!save_changes(&files, kept));
        settings::set(Settings::DEFAULT);
    }
}
