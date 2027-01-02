//! The mod's page in Options > Mods, and the file behind it.
use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{ClientHost, ConfigFile, ConfigFiles, ConfigPath, HostSide, Registrar, SettingSpec};

use crate::settings::{DEFAULT, DETAILS, FILE, PLACES, Settings};

pub const ID: &str = "transmog";
const SHOWN: &str = "render";
const DETAIL: &str = "tooltip";
const PAUSE: &str = "disable_during_pvp_duration";

/// Whether the file was read since the page last showed what is in it.
static READ: AtomicBool = AtomicBool::new(false);

pub fn register(registrar: &mut dyn Registrar) {
    let options = |setting: &str, names: &[&str]| -> Vec<String> {
        names.iter().map(|name| format!("transmog.config.{setting}.{}", name.to_lowercase())).collect()
    };
    let shown = options(SHOWN, &PLACES.map(|(name, _)| name));
    let detail = options(DETAIL, &DETAILS.map(|(name, _)| name));
    let label = |setting: &str| format!("transmog.config.{setting}");
    for spec in [
        SettingSpec::choice(SHOWN, label(SHOWN), shown, 1),
        SettingSpec::choice(DETAIL, label(DETAIL), detail, 2),
        SettingSpec::range(PAUSE, label(PAUSE), 0.0, 120.0, 1.0, 0.0).tooltip(label(PAUSE) + ".tooltip"),
    ] {
        if let Err(error) = registrar.register_setting(spec) {
            say!("[transmog] {error}");
        }
    }
}

fn write(files: &dyn ConfigFiles, settings: &Settings) {
    let written = ConfigPath::new(FILE).and_then(|file| files.write(&file, settings.write().as_bytes()));
    if let Err(error) = written {
        say!("[transmog] Failed to write config file to config/{FILE}: {error}");
    }
}

/// The game starts. The original reads its file only now, stops the game when it can't make anything of it, and writes it
/// again.
pub fn loaded(host: HostSide, config: &ConfigFile) {
    if config.mod_id != ID {
        return;
    }
    let settings = match Settings::read(&config.text) {
        Ok(settings) => settings,
        Err(error) => panic!("[transmog] config/{FILE} can't be read: {error}. Correct it, or take the file away."),
    };
    settings.apply();
    READ.store(true, Ordering::Relaxed);
    if settings.write() != config.text {
        match host {
            HostSide::Server(host) => write(host.config_files(), &settings),
            HostSide::Client(host) => write(host.config_files(), &settings),
        }
    }
}

/// The page shows what the file says.
pub fn show(host: &mut dyn ClientHost) {
    if !READ.swap(false, Ordering::Relaxed) {
        return;
    }
    let now = Settings::now();
    let place = |index: Option<usize>, default: usize| index.unwrap_or(default).to_string();
    let shown = PLACES.iter().position(|(_, it)| Some(*it) == now.shown);
    let detail = DETAILS.iter().position(|(_, it)| Some(*it) == now.detail);
    for (key, value) in [
        (SHOWN, place(shown, 1)),
        (DETAIL, place(detail, 2)),
        (PAUSE, format!("{:?}", f64::from(now.pause.clamp(0, 120)))),
    ] {
        if host.setting(ID, key).as_deref() != Some(&*value) {
            host.set_setting(ID, key, &value);
        }
    }
}

/// `now` with what the page has for `key`.
fn picked(now: Settings, key: &str, value: &str) -> Option<Settings> {
    let place = value.trim().parse::<usize>().ok();
    Some(match key {
        SHOWN => Settings { shown: Some(PLACES.get(place?)?.1), ..now },
        DETAIL => Settings { detail: Some(DETAILS.get(place?)?.1), ..now },
        PAUSE => Settings { pause: value.trim().parse::<f64>().ok()?.round() as i32, ..now },
        _ => return None,
    })
}

/// A player changed something on the page.
pub fn changed(host: &mut dyn ClientHost, key: &str) {
    let settings = host.setting(ID, key).and_then(|value| picked(Settings::now(), key, &value));
    if let Some(settings) = settings {
        settings.apply();
        write(host.config_files(), &settings);
    }
}

pub fn default_text() -> String {
    DEFAULT.write()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::Where;
    use crate::settings::Detail;

    #[test]
    fn what_a_player_picks_is_all_that_changes() {
        assert_eq!(picked(DEFAULT, SHOWN, "2"), Some(Settings { shown: Some(Where::Everywhere), ..DEFAULT }));
        assert_eq!(picked(DEFAULT, DETAIL, "0"), Some(Settings { detail: Some(Detail::None), ..DEFAULT }));
        assert_eq!(picked(DEFAULT, PAUSE, "30.0"), Some(Settings { pause: 30, ..DEFAULT }));
        assert_eq!(picked(DEFAULT, SHOWN, "3"), None);
        assert_eq!(picked(DEFAULT, "other", "1"), None);
    }
}
