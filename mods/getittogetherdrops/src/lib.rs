//! Get It Together, Drops! for Horizon: dropped items merge from further apart.
//!
//! The rules live here, free of game types, so they can be tested. The helpers in
//! `src/mixins/` connect them to the game.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use config_file::{Folder, Shared};
use mod_api::{
    Config, ConfigKind, Hooks, HostSide, Registrar, RegistrationContext, ServerHost,
    ServerTickEvent, ServerTickPhase, SettingSpec,
};

pub mod config_file;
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

/// The settings file: one in the config folder for all worlds, or a world's own copy.
const FILE: &str = "getittogetherdrops-server.toml";

/// The folder of the world being played, told by the mixin `which_world` when its configs load.
static WORLD: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn world_opens(folder: &Path) {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(folder.to_owned());
}

/// The folder with the world's own copy of the settings file, when it has one. Horizon reads it for a mod, but has no way to write it.
fn own_copy() -> Option<PathBuf> {
    let world = WORLD.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let folder = world.join("serverconfig");
    folder.join(FILE).is_file().then_some(folder)
}

/// The folder of a world's own copies.
struct OwnFolder<'a>(&'a Path);

impl Folder for OwnFolder<'_> {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(name)).ok()
    }
    /// The file is written whole or not at all.
    fn write(&self, name: &str, bytes: &[u8]) {
        let (file, part) = (self.0.join(name), self.0.join(format!("{name}.part")));
        if let Err(error) = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, &file)) {
            eprintln!("[{MOD_ID}] couldn't save {}: {error}", file.display());
        }
    }
    fn delete(&self, name: &str) {
        if let Err(error) = std::fs::remove_file(self.0.join(name)) {
            eprintln!("[{MOD_ID}] couldn't delete {name}: {error}");
        }
    }
}

/// A config was read or read again. Every mod hears of every mod's, so this looks whose it is.
fn loaded(host: HostSide, config: &mod_api::ConfigFile, starting: bool) {
    if config.mod_id != MOD_ID {
        return;
    }
    let unreadable = match host {
        HostSide::Server(host) => {
            take_over(config, host.config_files(), |key| host.setting(MOD_ID, key))
        }
        HostSide::Client(host) => {
            take_over(config, host.config_files(), |key| host.setting(MOD_ID, key))
        }
    };
    // The original reads the radius, then fails with a ClassCastException. That stops a game that is starting. In one
    // that runs it only gets into the log, and what `checkY` said before goes on counting.
    if unreadable {
        let told = format!("[{MOD_ID}] checkY in {FILE} is written in quotes, which the mod can't read. Take the quotes away.");
        assert!(!starting, "{told}");
        eprintln!("{told}");
    }
}

/// Takes the settings from `config`, once what a player changed on the page with no world open is
/// in the file. While configs load the game refuses a mod everything but these two reads.
fn take_over(
    config: &mod_api::ConfigFile,
    files: &dyn mod_api::ConfigFiles,
    kept: impl Fn(&str) -> Option<String>,
) -> bool {
    let shared = Shared { mod_id: MOD_ID, files };
    let own = own_copy();
    let own = own.as_deref().map(OwnFolder);
    let folder = own.as_ref().map_or(&shared as &dyn Folder, |own| own);
    let mut text = config.text.to_string();
    // A change made with no world open goes to the file the worlds share.
    if page::save_changes(&shared, kept, &shared) && own.is_none() {
        text = page::read(&shared, FILE).unwrap_or(text);
    }
    let (mut settings, checked) = settings::parse(&text);
    let unreadable = settings::unreadable(&checked);
    if unreadable {
        settings.check_y = settings::get().check_y;
    }
    settings::set(settings);
    page::settings_read();
    config_file::put_right(folder, MOD_ID, FILE, &text, &checked);
    unreadable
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
        let own = own_copy();
        let own = own.as_deref().map(OwnFolder);
        let shared = Shared { mod_id: MOD_ID, files: host.config_files() };
        page::update(
            &shared,
            |key| host.setting(MOD_ID, key),
            |key, value| host.set_setting(MOD_ID, key, value),
            own.as_ref().map_or(&shared, |own| own),
        );
    }

    fn config_loading(&self, host: HostSide, event: &mut mod_api::ConfigLoadingEvent<'_>) {
        loaded(host, event.config, true);
    }

    fn config_reloading(&self, host: HostSide, event: &mut mod_api::ConfigReloadingEvent<'_>) {
        loaded(host, event.config, false);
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

    /// The game's own rule for what a mod may do while configs load, which it otherwise only
    /// applies in a real game: a refused call skips the whole hook, and the settings with it.
    #[test]
    fn the_settings_file_is_read_while_the_game_starts() {
        use mod_api::__private::{ModPhase, PhaseOwner, contain_phase_refusals};
        let _alone = settings::tests::alone();
        settings::set(settings::Settings::DEFAULT);
        let read = |mod_id: &str, text: &str, starting: bool| {
            let config = mod_api::ConfigFile::from(mod_api::__private::built::ConfigFile {
                mod_id: mod_id.to_owned(),
                kind: mod_api::ConfigKind::Server,
                file: FILE.to_owned(),
                text: text.to_owned(),
            });
            let refused =
                contain_phase_refusals(|| loaded(HostSide::Server(&mut StartingHost), &config, starting));
            assert!(refused.is_ok(), "{refused:?}");
            let now = settings::get();
            (now.radius, now.check_y)
        };
        let load = |mod_id: &str, text: &str| read(mod_id, text, true);
        let _phase = PhaseOwner::scope(ModPhase::Config);
        assert_eq!(load(MOD_ID, "radius = 0.5\ncheckY = false\n"), (0.5, false));
        assert_eq!(load("another_mod", "radius = 90.0"), (0.5, false));
        assert_eq!(load(MOD_ID, settings::DEFAULT_TEXT), (2.0, true));
        // In quotes: the radius counts, checkY stays as it was, and a game that starts stops.
        let quoted = "radius = 3.0\ncheckY = \"false\"\n";
        assert_eq!(read(MOD_ID, quoted, false), (3.0, true));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| load(MOD_ID, quoted))).is_err());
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
