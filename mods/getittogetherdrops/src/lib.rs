//! Get It Together, Drops! for Horizon: dropped items merge from further apart.
//!
//! The rules live here, free of game types, so they can be tested. The helpers in
//! `src/mixins/` connect them to the game.
use std::sync::atomic::{AtomicU32, Ordering};

use mod_api::{
    Config, ConfigKind, ConfigPath, Hooks, HostSide, Registrar, RegistrationContext, ServerHost,
    ServerTickEvent, ServerTickPhase, SettingSpec,
};

pub mod merge;
pub mod page;
pub mod settings;

pub const MOD_ID: &str = "getittogetherdrops";

/// Items that never merge.
pub const DO_NOT_COMBINE: &str = "getittogetherdrops:do_not_combine";
/// Items the mod leaves to the vanilla rules.
pub const IGNORED: &str = "getittogetherdrops:ignored";

/// What the mod does with one kind of item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Merges within the configured distance.
    Wide,
    /// Left to the vanilla rules. Wins over [`Rule::Never`].
    Vanilla,
    Never,
}

/// The rule for an item, given a check for whether it is in a tag.
pub fn rule(in_tag: impl Fn(&str) -> bool) -> Rule {
    if in_tag(IGNORED) {
        Rule::Vanilla
    } else if in_tag(DO_NOT_COMBINE) {
        Rule::Never
    } else {
        Rule::Wide
    }
}

/// Whether the game's own merge must leave an item alone, because it never merges or because
/// the mod's search takes its place. At the vanilla settings the game's own search is the same.
pub fn replaces_vanilla(rule: Rule, settings: settings::Settings) -> bool {
    match rule {
        Rule::Never => true,
        Rule::Wide => !settings.is_vanilla(),
        Rule::Vanilla => false,
    }
}

#[derive(Default)]
struct Mod;

/// Ticks since the page was last looked at.
static WAITED: AtomicU32 = AtomicU32::new(0);

/// The file every world without its own copy uses.
fn config_path() -> Option<ConfigPath> {
    ConfigPath::new(&format!("{MOD_ID}-server.toml")).ok()
}

/// A config was read or read again. Every mod hears of every mod's, so this looks whose it is.
fn loaded(host: HostSide, config: &mod_api::ConfigFile) {
    if config.mod_id != MOD_ID {
        return;
    }
    match host {
        HostSide::Server(host) => {
            take_over(config, host.config_files(), |key| host.setting(MOD_ID, key))
        }
        HostSide::Client(host) => {
            take_over(config, host.config_files(), |key| host.setting(MOD_ID, key))
        }
    }
}

/// Takes the settings from `config`, once what a player changed on the page with no world open is
/// in the file. While configs load the game refuses a mod everything but these two reads.
fn take_over(
    config: &mod_api::ConfigFile,
    files: &dyn mod_api::ConfigFiles,
    kept: impl Fn(&str) -> Option<String>,
) {
    let read = || page::read(files, config_path());
    let mut text = config.text.to_string();
    // A world's own copy can't be written from here, only the file the others share.
    let shared = read().as_deref() == Some(&*text);
    if page::save_changes(files, kept) && shared {
        text = read().unwrap_or(text);
    }
    let Some(corrected) = load(&config.mod_id, &config.file, &text) else {
        return;
    };
    page::settings_read();
    // Unusable values are corrected in the file, as in the original.
    if shared && corrected != text {
        page::write(files, config_path(), &corrected);
    }
}

/// Takes the settings from `text` when they are this mod's, and gives the text back with unusable
/// values corrected.
fn load(mod_id: &str, file: &str, text: &str) -> Option<String> {
    if mod_id != MOD_ID {
        return None;
    }
    let (settings, problems) = settings::parse(text);
    let corrected = if problems.is_empty() {
        text.to_owned()
    } else {
        settings::write(text, settings)
    };
    for problem in problems {
        eprintln!("[{MOD_ID}] {file}: {problem}");
    }
    settings::set(settings);
    Some(corrected)
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register_configs(&self, _: HostSide, event: &mut mod_api::RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(
            MOD_ID,
            ConfigKind::Server,
            settings::DEFAULT_TEXT,
        ));
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let default = settings::Settings::DEFAULT;
        let text = |name: &str| format!("{MOD_ID}.configuration.{name}");
        let (min, max) = (settings::MIN_RADIUS, settings::MAX_RADIUS);
        let distance = SettingSpec::range(
            page::RADIUS,
            text("radius"),
            min,
            max,
            page::STEP,
            default.radius,
        )
        .tooltip(text("radius.tooltip"));
        let up_and_down = SettingSpec::toggle(page::CHECK_Y, text("checkY"), default.check_y)
            .tooltip(text("checkY.tooltip"));
        for spec in [distance, up_and_down] {
            if let Err(error) = registrar.register_setting(spec) {
                eprintln!("[{MOD_ID}] {error}");
            }
        }
    }

    /// Once a second, a change on the page goes to the config file, which the game then reads
    /// again. Settings just read go to the page at once.
    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. })
            || WAITED.fetch_add(1, Ordering::Relaxed) < 20 && !page::is_stale()
        {
            return;
        }
        WAITED.store(0, Ordering::Relaxed);
        page::update(
            host.config_files(),
            |key| host.setting(MOD_ID, key),
            |key, value| host.set_setting(MOD_ID, key, value),
        );
    }

    fn config_loading(&self, host: HostSide, event: &mut mod_api::ConfigLoadingEvent<'_>) {
        loaded(host, event.config);
    }

    fn config_reloading(&self, host: HostSide, event: &mut mod_api::ConfigReloadingEvent<'_>) {
        loaded(host, event.config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignored_wins_over_do_not_combine() {
        assert_eq!(rule(|_| false), Rule::Wide);
        assert_eq!(rule(|tag| tag == DO_NOT_COMBINE), Rule::Never);
        assert_eq!(rule(|_| true), Rule::Vanilla);
        assert_eq!(rule(|tag| tag == IGNORED), Rule::Vanilla);
    }

    #[test]
    fn vanilla_merging_stops_for_every_item_the_mod_handles() {
        use settings::Settings;
        for (rule, by_default, at_vanilla) in [
            (Rule::Wide, true, false),
            (Rule::Never, true, true),
            (Rule::Vanilla, false, false),
        ] {
            assert_eq!(replaces_vanilla(rule, Settings::DEFAULT), by_default);
            assert_eq!(replaces_vanilla(rule, Settings::VANILLA), at_vanilla);
        }
    }

    /// Horizon refuses a mod for the server alone that needs something on the client.
    #[test]
    fn players_do_not_need_the_mod() {
        let mods = [mod_api::ModEntry::new(MOD_ID, Box::new(Mod))];
        let needs = mod_api::testing::with_mods(mods.into(), || {
            assert_eq!(mod_api::__private::mods().len(), 1);
            mod_api::__private::client_requirement(MOD_ID)
        });
        assert_eq!(needs, None);
    }

    #[test]
    fn only_this_mods_config_changes_the_settings() {
        let _alone = settings::tests::alone();
        load(MOD_ID, "test.toml", "radius = 7.0\ncheckY = true");
        load("another_mod", "test.toml", "radius = 90.0");
        let now = settings::get();
        assert_eq!((now.radius, now.check_y), (7.0, true));
        load(MOD_ID, "test.toml", settings::DEFAULT_TEXT);
        assert_eq!(settings::get(), settings::Settings::DEFAULT);
    }

    /// The game's own rule for what a mod may do while configs load, which it otherwise only
    /// applies in a real game: a refused call skips the whole hook, and the settings with it.
    #[test]
    fn the_settings_file_is_read_while_the_game_starts() {
        use mod_api::__private::{ModPhase, PhaseOwner, contain_phase_refusals};
        let _alone = settings::tests::alone();
        settings::set(settings::Settings::DEFAULT);
        let config = mod_api::ConfigFile::from(mod_api::__private::built::ConfigFile {
            mod_id: MOD_ID.to_owned(),
            kind: mod_api::ConfigKind::Server,
            file: format!("{MOD_ID}-server.toml"),
            text: "radius = 0.5\ncheckY = false\n".to_owned(),
        });
        let _phase = PhaseOwner::scope(ModPhase::Config);
        let refused =
            contain_phase_refusals(|| loaded(HostSide::Server(&mut StartingHost), &config));
        assert!(refused.is_ok(), "{refused:?}");
        let now = settings::get();
        assert_eq!((now.radius, now.check_y), (0.5, false));
        settings::set(settings::Settings::DEFAULT);
    }

    /// Answers the two reads allowed while configs load. Anything else goes to the game's check.
    struct StartingHost;
    impl mod_api::Host for StartingHost {}
    mod_api::impl_host_areas!(StartingHost, except(config));
    impl mod_api::prelude::ConfigHost for StartingHost {
        fn config_files(&self) -> &'static dyn mod_api::ConfigFiles {
            Box::leak(Box::<page::tests::Files>::default())
        }
        fn setting(&self, _: &str, _: &str) -> Option<String> {
            None
        }
    }
    impl mod_api::ServerHost for StartingHost {}
    mod_api::impl_server_host_areas!(StartingHost);
}
