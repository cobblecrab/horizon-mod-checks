//! Toast Control for Horizon: which pop-ups come in the corner of the screen, where, how many and how they look.
//!
//! What the original decides is here, free of game types. `src/game` and `src/mixins` connect it to Horizon.
use mod_api::{
    ClientHost, Config, ConfigFile, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, Flow,
    Hooks, HostSide, InputKeyEvent, KeyRegistration, RegisterConfigsEvent, Registrar,
    RegistrationContext, ToastAddEvent,
};

#[macro_use]
mod say;
pub mod java_config;
pub mod pictures;
pub mod rules;
pub mod settings;
pub mod song;

pub const ID: &str = "toastcontrol";
const FILE: &str = "toastcontrol-client.toml";
const CLEAR: &str = "clear";

fn load(host: HostSide, config: &ConfigFile) {
    if config.mod_id != ID {
        return;
    }
    let files = match host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    let (new, checked, wrong) = settings::parse(&config.text);
    settings::set(new);
    java_config::put_right(
        &java_config::Shared { mod_id: ID, files },
        ID,
        FILE,
        &config.text,
        &checked,
    );
    for line in wrong {
        say!("[{ID}] {line}");
    }
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        registrar.register_key_mapping(
            KeyRegistration::new(CLEAR, "key.keyboard.j")
                .label("key.toastcontrol.clear")
                .category("key.category.toastcontrol.category"),
        );
    }

    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event
            .configs
            .push(Config::new(ID, ConfigKind::Client, settings::DEFAULT_TEXT));
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        load(host, event.config);
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        load(host, event.config);
        if event.config.mod_id == ID {
            rules::ask_anew();
        }
    }

    fn toast_add(&self, _: &dyn ClientHost, event: &mut ToastAddEvent<'_>) -> Flow {
        let kind = rules::Kind::of(event.kind);
        let settings = settings::get();
        if settings.print && kind != rules::Kind::Music {
            say!("[{ID}] {}", kind.told());
        }
        if rules::blocked(kind, &settings) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// The original looks at its key whenever any key does something.
    fn input_key(&self, host: &mut dyn ClientHost, _: &mut InputKeyEvent<'_>) {
        if host.is_down(ID, CLEAR) {
            rules::ask_clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{ConfigEntry, ConfigFileError, ConfigPath, ConfigStat};

    #[test]
    fn the_settings_file_is_read_while_the_game_starts() {
        use mod_api::__private::{ModPhase, PhaseOwner, contain_phase_refusals};
        let load = |mod_id: &str, text: &str| {
            let config = ConfigFile::from(mod_api::__private::built::ConfigFile {
                mod_id: mod_id.to_owned(),
                kind: ConfigKind::Client,
                file: FILE.to_owned(),
                text: text.to_owned(),
            });
            let refused =
                contain_phase_refusals(|| load(HostSide::Server(&mut StartingHost), &config));
            assert!(refused.is_ok(), "{refused:?}");
            settings::get().count
        };
        let _phase = PhaseOwner::scope(ModPhase::Config);
        let five = settings::DEFAULT_TEXT.replace("toast_count = 3", "toast_count = 5");
        assert_eq!(load(ID, &five), 5);
        assert_eq!(load("another_mod", settings::DEFAULT_TEXT), 5);
        assert_eq!(load(ID, settings::DEFAULT_TEXT), 3);
    }

    struct NoFiles;
    impl mod_api::ConfigFiles for NoFiles {
        fn read(&self, _: &ConfigPath) -> Result<Vec<u8>, ConfigFileError> {
            unreachable!()
        }
        fn write(&self, _: &ConfigPath, _: &[u8]) -> Result<(), ConfigFileError> {
            unreachable!()
        }
        fn list(
            &self,
            _: &ConfigPath,
            _: Option<&str>,
            _: u32,
        ) -> Result<Vec<ConfigEntry>, ConfigFileError> {
            unreachable!()
        }
        fn stat(&self, _: &ConfigPath) -> Result<Option<ConfigStat>, ConfigFileError> {
            unreachable!()
        }
        fn delete(&self, _: &ConfigPath) -> Result<(), ConfigFileError> {
            unreachable!()
        }
    }

    /// Answers the two reads allowed while configs load. Anything else goes to the game's check.
    struct StartingHost;
    impl mod_api::Host for StartingHost {}
    mod_api::impl_host_areas!(StartingHost, except(config));
    impl mod_api::prelude::ConfigHost for StartingHost {
        fn config_files(&self) -> &'static dyn mod_api::ConfigFiles {
            &NoFiles
        }
        fn setting(&self, _: &str, _: &str) -> Option<String> {
            None
        }
    }
    impl mod_api::ServerHost for StartingHost {}
    mod_api::impl_server_host_areas!(StartingHost);
}
