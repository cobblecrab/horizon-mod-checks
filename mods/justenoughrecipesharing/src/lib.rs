//! Just Enough Recipe Sharing for Horizon: a button beside every recipe in JEI that shows the recipe to everyone, in the chat.
//!
//! A port of Starforcraft's mod (MIT). `PORT.md` lists what it does. The changes to the game itself are in `src/mixins` and `src/game`.
use config_file::{Folder, Shared};
use cooldown::Cooldown;
use mod_api::{
    ClientHost, ClientTickPostEvent, Config, ConfigFile, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, Flow, Hooks, HostSide, IPayloadContext, PayloadId,
    RegisterConfigsEvent, Registrar, RegistrationContext, ScreenMouseButtonPressedPreEvent, SettingChangedEvent, SettingSpec, Text, ToClient,
};
use packet::Share;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

#[macro_use]
mod say;
pub mod chat;
pub mod config_file;
pub mod cooldown;
pub mod message;
pub mod packet;
pub mod room;
pub mod settings;
pub mod share;
pub mod store;

pub const ID: &str = "justenoughrecipesharing";
/// Both ways: from a player to the server, and from there to everyone.
pub const CHANNEL: &str = "justenoughrecipesharing:share_recipe_data";
const FILE: &str = "justenoughrecipesharing-client.toml";
/// The setting on the page. Horizon takes no capitals there, so it isn't the name in the file.
const PAGE: &str = "show_shared_recipes_in_chat";
/// Its words. NeoForge doesn't find the explanation in the language file, which is there for Fabric, and shows the one from the file.
const LABEL: &str = "text.autoconfig.justenoughrecipesharing.option.showSharedRecipesInChat";

/// The page has to show what the file says.
static STALE: AtomicBool = AtomicBool::new(false);
static EVERYONE: OnceLock<ToClient<Share>> = OnceLock::new();

#[derive(Default)]
struct Mod;

/// `handleServer`: everyone hears it, the player who shares too, unless that player just did.
fn shared(share: &Share, cx: &mut dyn IPayloadContext, wait: &Cooldown) -> Result<(), String> {
    let player = cx.player().map_err(|error| format!("{error:?}"))?;
    let host = cx.server_host().map_err(|error| format!("{error:?}"))?;
    if let Some(seconds) = wait.ask(player.uuid(), cooldown::now()) {
        let line = Text::translate("misc.justenoughrecipesharing.share_cooldown", vec![Text::literal(seconds.to_string())]);
        return player.tell(host, line).map(|_| ()).map_err(|error| format!("{error:?}"));
    }
    let everyone = EVERYONE.get().ok_or("not registered")?;
    everyone.send_to_all(host, share).map(|_| ()).map_err(|error| format!("{error:?}"))
}

fn load_config(host: HostSide, config: &ConfigFile) {
    if config.mod_id != ID {
        return;
    }
    let checked = settings::load(&config.text);
    STALE.store(true, Ordering::Relaxed);
    let files = match &host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    config_file::put_right(&Shared { mod_id: ID, files }, ID, FILE, &config.text, &checked);
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(ID, ConfigKind::Client, settings::TEXT));
    }
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let show = SettingSpec::toggle(PAGE, LABEL, true).tooltip("Whether shared recipes should appear in chat.");
        if let Err(error) = registrar.register_setting(show) {
            say!("[{ID}] {error}");
        }
        let wait = Cooldown::default();
        let mut payloads = registrar.payload_handlers();
        // The original gives its name where the version goes.
        let (_, everyone) = payloads.registrar(ID).play_bidirectional_typed::<Share>(
            PayloadId(CHANNEL.into()),
            move |share, cx| shared(&share, cx, &wait),
            |share, cx| {
                share::receive(&*cx.client_host().map_err(|error| format!("{error:?}"))?, share);
                Ok(())
            },
        );
        let _ = EVERYONE.set(everyone);
        share::register();
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        load_config(host, event.config);
    }
    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        load_config(host, event.config);
    }
    /// The player changed it on the page: the file is written, and the game then reads it again.
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id != ID || event.key != PAGE {
            return;
        }
        if let Some(show) = host.setting(ID, PAGE).and_then(|value| value.parse().ok()) {
            let folder = Shared { mod_id: ID, files: host.config_files() };
            let text = folder.read(FILE).and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default();
            folder.write(FILE, settings::with(&text, show).as_bytes());
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if STALE.swap(false, Ordering::Relaxed) {
            let show = settings::show().to_string();
            if host.setting(ID, PAGE).as_ref() != Some(&show) {
                host.set_setting(ID, PAGE, &show);
            }
        }
    }

    /// `ChatScreenMixin`. What the game does with the click stays as it is.
    fn screen_mouse_button_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        if event.button == 0 && matches!(event.screen.id, "chat" | "chat/in_bed") {
            chat::click(host, event.screen.mouse.map(f64::from));
        }
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{ConfigFileError, ConfigPath};

    #[test]
    fn horizon_can_load_it() {
        let mods = [mod_api::ModEntry::new(ID, Box::new(Mod))];
        let needs = mod_api::testing::with_mods(mods.into(), || mod_api::__private::client_requirement(ID));
        // Both sides need it, so it may listen to what the player does.
        assert!(needs.is_some());
        assert!(EVERYONE.get().is_some());
    }

    /// While configs load, the game refuses a mod nearly everything, and one refused call skips the whole hook.
    #[test]
    fn the_settings_file_is_read_while_the_game_starts() {
        use mod_api::__private::{ModPhase, PhaseOwner, contain_phase_refusals};
        let load = |mod_id: &str, text: &str| {
            let file = mod_api::__private::built::ConfigFile { mod_id: mod_id.into(), kind: ConfigKind::Client, file: FILE.into(), text: text.into() };
            let refused = contain_phase_refusals(|| load_config(HostSide::Client(&mut Starting), &ConfigFile::from(file)));
            assert!(refused.is_ok(), "{refused:?}");
            settings::show()
        };
        let _phase = PhaseOwner::scope(ModPhase::Config);
        assert!(!load(ID, "showSharedRecipesInChat = false\n"));
        assert!(!load("another_mod", "showSharedRecipesInChat = true\n"));
        assert!(load(ID, settings::TEXT));
    }

    struct NoFiles;
    impl mod_api::ConfigFiles for NoFiles {
        fn read(&self, _: &ConfigPath) -> Result<Vec<u8>, ConfigFileError> {
            Err(ConfigFileError::NotFound)
        }
        fn write(&self, _: &ConfigPath, _: &[u8]) -> Result<(), ConfigFileError> {
            Ok(())
        }
        fn list(&self, _: &ConfigPath, _: Option<&str>, _: u32) -> Result<Vec<mod_api::ConfigEntry>, ConfigFileError> {
            Ok(vec![])
        }
        fn stat(&self, _: &ConfigPath) -> Result<Option<mod_api::ConfigStat>, ConfigFileError> {
            Ok(None)
        }
        fn delete(&self, _: &ConfigPath) -> Result<(), ConfigFileError> {
            Err(ConfigFileError::NotFound)
        }
    }

    struct Starting;
    impl mod_api::Host for Starting {}
    mod_api::impl_host_areas!(Starting, except(config));
    impl mod_api::prelude::ConfigHost for Starting {
        fn config_files(&self) -> &'static dyn mod_api::ConfigFiles {
            &NoFiles
        }
    }
    impl ClientHost for Starting {}
    mod_api::impl_client_host_areas!(Starting);
}
