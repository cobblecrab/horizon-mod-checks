//! The mod's page in Options > Mods, in place of NeoForge's `ConfigurationScreen`. A click goes to the settings file.
use crate::config_file::{Folder, Shared};
use crate::{ID, settings};
use mod_api::{ClientHost, Registrar, SettingSpec};
use std::sync::atomic::{AtomicBool, Ordering};

/// Every switch: its name on the page and in the file.
const SWITCHES: [(&str, &str); 5] = [
    ("guides.ignore_translated", settings::IGNORE_TRANSLATED),
    (
        "guides.hide_missing_recipes",
        settings::HIDE_MISSING_RECIPES,
    ),
    ("gui.adaptive_scaling", settings::ADAPTIVE_SCALING),
    ("gui.full_width", settings::FULL_WIDTH),
    ("debug.overlays", settings::DEBUG),
];
/// The only one with its own words for under the pointer. The others show what the file says, as in Java.
const WITH_WORDS: &str = settings::IGNORE_TRANSLATED;

/// Whether the settings changed since the page last showed them.
static STALE: AtomicBool = AtomicBool::new(false);

pub fn settings_changed() {
    STALE.store(true, Ordering::Relaxed);
}

/// The name without the part of the file it stands in.
fn short(setting: &str) -> &str {
    setting.rsplit('.').next().unwrap_or(setting)
}

/// What the file says above a setting.
fn note(setting: &str) -> &'static str {
    let line = format!("{} = ", short(setting));
    let mut above = "";
    for text in settings::TEXT.lines().map(str::trim_start) {
        if text.starts_with(&line) {
            return above;
        }
        above = text.strip_prefix('#').unwrap_or_default();
    }
    ""
}

pub fn register(registrar: &mut dyn Registrar) {
    for (key, setting) in SWITCHES {
        let label = format!("{ID}.configuration.{}", short(setting));
        let told = match setting {
            WITH_WORDS => format!("{label}.tooltip"),
            _ => note(setting).to_owned(),
        };
        let spec = SettingSpec::toggle(key, label, settings::first(setting)).tooltip(told);
        if let Err(error) = registrar.register_setting(spec) {
            say!("[{ID}] {error}");
        }
    }
}

/// The page shows what counts now.
pub fn show(host: &mut dyn ClientHost) {
    if !STALE.load(Ordering::Relaxed) || !STALE.swap(false, Ordering::Relaxed) {
        return;
    }
    for (key, setting) in SWITCHES {
        let value = settings::is_on(setting).to_string();
        if host.setting(ID, key).as_deref() != Some(&*value) {
            host.set_setting(ID, key, &value);
        }
    }
}

/// A player clicked a switch on the page.
pub fn changed(host: &mut dyn ClientHost, key: &str) {
    let on = host
        .setting(ID, key)
        .and_then(|value| value.trim().parse::<bool>().ok());
    let known = SWITCHES.into_iter().find(|(name, _)| *name == key);
    let (Some(on), Some((_, setting))) = (on, known) else {
        return;
    };
    if settings::is_on(setting) != on {
        let folder = Shared {
            mod_id: ID,
            files: host.config_files(),
        };
        folder.write(settings::FILE, settings::set(setting, on).as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_switch_has_its_words() {
        for (_, setting) in SWITCHES {
            assert!(note(setting).ends_with('.'), "{setting}");
        }
        assert_eq!(
            note(settings::DEBUG),
            "Show debugging overlays in GUI on mouse-over."
        );
    }
}
