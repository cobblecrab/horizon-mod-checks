//! Unrestricted for Horizon: chat can't be reported, and a server can ask its players to have the mod.
//!
//! What needs no game types lives here, so it can be tested. The helpers in `src/mixins/` connect it to the game.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mod_api::text::{TextContent, TextStyle};
use config_file::{Folder, Shared};
use mod_api::{
    ClientConnectionInitEvent, ClientHost, ClientPlayerLoggingInEvent, ClientPlayerLoggingOutEvent, ClientTickPostEvent,
    Config, ConfigFile, ConfigFiles, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, Flow, Hooks, HostSide,
    IPayloadContext, IPayloadHandler, PayloadBytes, PayloadHandleError, PayloadId, RegisterConfigsEvent, Registrar,
    RegistrationContext, ServerHost, ServerPacketEvent, ServerStoppedEvent, ServerboundPacketBodyEvent,
    SettingChangedEvent, Text, ToastAddEvent, ToastKind,
};

#[macro_use]
mod say;
pub mod client;
pub mod commands;
pub mod config_file;
pub mod page;
pub mod settings;

pub const MOD_ID: &str = "unrestricted";
/// Nothing is ever sent on it. Both sides having it means that both sides have the mod.
pub const CHANNEL: &str = "unrestricted:present";

/// The folder of the world being played, told by the mixin `which_world` when its configs load.
static WORLD: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn world_opens(folder: &Path) {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(folder.to_owned());
}

fn world_closes() {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The folder with the world's own copy of the server settings, when it has one. Horizon reads it for a mod, but has no
/// way to write it.
fn own_copy() -> Option<PathBuf> {
    let world = WORLD.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let folder = world.join("serverconfig");
    folder.join(settings::SERVER_FILE).is_file().then_some(folder)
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
            say!("[{MOD_ID}] couldn't save {}: {error}", file.display());
        }
    }
    fn delete(&self, name: &str) {
        if let Err(error) = std::fs::remove_file(self.0.join(name)) {
            say!("[{MOD_ID}] couldn't delete {name}: {error}");
        }
    }
}

/// Does `work` with the folder of the server settings in use: the world's own copy, or the one all worlds share.
fn with_server_folder<T>(files: &dyn ConfigFiles, work: impl FnOnce(&dyn Folder) -> T) -> T {
    match own_copy() {
        Some(folder) => work(&OwnFolder(&folder)),
        None => work(&Shared { mod_id: MOD_ID, files }),
    }
}

/// A config was read or read again. Every mod hears of every mod's, so this looks whose it is.
fn loaded(host: HostSide, config: &ConfigFile) {
    if config.mod_id != MOD_ID {
        return;
    }
    let files = match &host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    if config.kind == ConfigKind::Client {
        let (client, checked) = settings::parse_client(&config.text);
        settings::set_client(client);
        config_file::put_right(&Shared { mod_id: MOD_ID, files }, MOD_ID, settings::CLIENT_FILE, &config.text, &checked);
    } else {
        let (server, checked) = settings::parse_server(&config.text);
        settings::set_server(server);
        with_server_folder(files, |folder| {
            config_file::put_right(folder, MOD_ID, settings::SERVER_FILE, &config.text, &checked);
        });
    }
    page::settings_read();
}

struct Silent;

impl IPayloadHandler for Silent {
    fn handle(&self, _: PayloadBytes, _: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        Ok(())
    }
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(MOD_ID, ConfigKind::Server, settings::SERVER_TEXT));
        event.configs.push(Config::new(MOD_ID, ConfigKind::Client, settings::CLIENT_TEXT));
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        page::register(registrar);
        // Players without the mod may join, and players with it may join a server without it.
        let mut payloads = registrar.payload_handlers();
        payloads.registrar("1").optional().play_bidirectional(
            PayloadId(CHANNEL.to_owned()),
            Arc::new(Silent),
            Some(Arc::new(Silent)),
        );
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        loaded(host, event.config);
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        loaded(host, event.config);
    }

    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        world_closes();
        page::settings_read();
    }

    /// The server never learns a player's chat key, so nothing a player says counts as signed.
    #[cfg(not(target_arch = "wasm32"))] // Horizon's check also builds for wasm, which has no such list.
    #[listener(packets = ["minecraft:chat_session_update", "minecraft:chat_command_signed"])]
    fn serverbound_packet_body(&self, _: &mut dyn ServerHost, event: &mut ServerboundPacketBodyEvent<'_>) -> Flow {
        match event.packet.id.to_string().as_str() {
            "minecraft:chat_session_update" => {
                event.cancelled = true;
                return Flow::Cancel;
            }
            "minecraft:chat_command_signed" => {
                if let Some(unsigned) = commands::without_signatures(event.body) {
                    *event.body = unsigned;
                }
            }
            _ => {}
        }
        Flow::Continue
    }

    /// The mixin `as_system_messages` does the work: it can also change which kind of packet goes out. Horizon only
    /// holds packets for it when a mod listens here.
    fn server_packet(&self, _: &mut dyn ServerHost, _: &mut ServerPacketEvent<'_>) -> Flow {
        Flow::Continue
    }

    /// Stays as it was when a server without the mod follows in the same connection, like in the original.
    fn client_connection_init(&self, host: &mut dyn ClientHost, event: &mut ClientConnectionInitEvent) {
        if host.has_channel(&PayloadId(CHANNEL.to_owned())) {
            client::joined();
        }
        client::set_external(event.external_server);
    }

    fn client_player_logging_in(&self, host: &mut dyn ClientHost, _: &mut ClientPlayerLoggingInEvent) {
        if client::warns() {
            let mut yellow = TextStyle::default();
            yellow.color = Some("yellow".to_owned());
            let line = Text::translate("chat.unrestricted.reportable_server", vec![]).with_style(yellow);
            if let Err(error) = host.chat_line(line) {
                say!("[{MOD_ID}] couldn't show the warning: {error:?}");
            }
        }
    }

    fn client_player_logging_out(&self, _: &mut dyn ClientHost, _: &mut ClientPlayerLoggingOutEvent) {
        client::left();
    }

    fn toast_add(&self, _: &dyn ClientHost, event: &mut ToastAddEvent<'_>) -> Flow {
        let warning = |title: &TextContent| matches!(title, TextContent::Translatable { key, .. } if key == "multiplayer.unsecureserver.toast.title");
        if event.kind == ToastKind::System && client::hides_toast() && warning(&event.title.content) {
            event.cancelled = true;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        page::changed(host, event.key);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        page::show(host);
    }
}
