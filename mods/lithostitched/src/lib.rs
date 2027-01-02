//! Lithostitched for Horizon: more tools for making landscapes and structures, for other mods and data packs.
//!
//! The rules are here. `src/game` and `src/mixins` tie them to the game.
use std::path::PathBuf;

// The game's side reads JSON with this one: the game was built with a serde_json of its own.
pub use serde_json;

use mod_api::{
    AddPackFindersEvent, ClientHost, ClientLevelLoadEvent, ClientPlayerLoggingOutEvent, DebugEntry, DebugEntryLinesEvent, DebugGroup, Hooks, HostSide,
    Identifier, LevelTickPreEvent, PackPosition, PackRegistration, PackType, PlayerCloneEvent, PlayerLoggedInEvent, PlayerLoggedOutEvent,
    RegisterDebugEntriesEvent, Registrar, RegistrationContext, ServerHost, ServerStoppedEvent, ServerTickEvent,
    ServerTickPhase, Text,
};

#[macro_use]
mod say;
pub mod api;
pub mod asked;
pub mod atmosphere;
pub mod biomes;
mod bounds;
pub mod compile;
pub mod density;
pub mod door;
pub mod draws;
pub mod engine;
pub mod fast_noise;
mod fast_noise_tables;
pub mod features;
pub mod gather;
pub mod injectors;
pub mod java_order;
pub mod jigsaw;
pub mod json;
pub mod land;
pub mod leaf;
pub mod modifiers;
pub mod placement;
pub mod placing;
pub mod predicate;
pub mod predicates;
pub mod processors;
pub mod random;
pub mod regex;
pub mod settings;
pub mod ships;
pub mod structures;
pub mod surface;
pub mod target;
pub mod world;

/// The folder of the game that is starting.
fn instance_folder(context: &RegistrationContext) -> Option<PathBuf> {
    match context.instance_dir() {
        #[cfg(unix)]
        Ok(mod_api::InstanceDirectory::Unix(bytes)) => {
            Some(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(bytes.clone()).into())
        }
        #[cfg(windows)]
        Ok(mod_api::InstanceDirectory::Windows(units)) => {
            Some(<std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(units).into())
        }
        _ => None,
    }
}

/// The line on the F3 screen that says in which region you are. It's off until the player switches it on.
const REGION_LINE: &str = "lithostitched:region";

#[derive(Default)]
struct Lithostitched;

#[mod_api::horizon_mod]
impl Hooks for Lithostitched {
    fn register(&self, registrar: &mut dyn Registrar, context: &RegistrationContext) {
        if let Some(folder) = instance_folder(context)
            && let Err(error) = settings::load(&folder.join("config"))
        {
            // The original's game doesn't start either.
            panic!("config/lithostitched.json can't be read: {error}");
        }
        atmosphere::register(registrar);
    }

    fn server_tick(&self, _: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickStart { .. } = event.phase {
            atmosphere::server_ticks();
        }
    }

    fn level_tick_pre(&self, host: HostSide<'_>, event: &mut LevelTickPreEvent) {
        atmosphere::level_tick(host, event.level);
    }

    fn player_clone(&self, _: &mut dyn ServerHost, event: &mut PlayerCloneEvent<'_>) {
        atmosphere::forget(event.player);
    }

    fn player_logged_out(&self, _: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        atmosphere::forget(event.player);
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        atmosphere::welcome(host, event.player);
    }

    fn client_player_logging_out(&self, _: &mut dyn ClientHost, _: &mut ClientPlayerLoggingOutEvent) {
        atmosphere::left();
    }

    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        atmosphere::closed();
    }

    fn client_level_load(&self, _: &mut dyn ClientHost, _: &mut ClientLevelLoadEvent<'_>) {
        atmosphere::new_level();
    }

    fn register_debug_entries(&self, _: &RegistrationContext, event: &mut RegisterDebugEntriesEvent<'_>) {
        event.entries.push(DebugEntry { id: REGION_LINE.to_owned(), group: DebugGroup::Position });
    }

    fn debug_entry_lines(&self, host: &dyn ClientHost, event: &mut DebugEntryLinesEvent<'_>) {
        if event.id == REGION_LINE {
            event.lines.extend(atmosphere::region_line(host));
        }
    }

    /// The maker's own tests: a folder of files that only counts when the settings ask for it.
    fn add_pack_finders(&self, _: HostSide<'_>, event: &mut AddPackFindersEvent<'_>) {
        if !settings::now().enable_debug_suite {
            return;
        }
        let place = Identifier::parse("lithostitched:data/lithostitched/datapacks/debug_suite").expect("a good name");
        let mut pack = PackRegistration::new(place, PackType::ServerData, Text::literal("Lithostitched resources"));
        pack.always_active = true;
        pack.position = PackPosition::Bottom;
        pack.hidden = true;
        if let Err(error) = event.packs.add_pack_finders(pack) {
            say!("[lithostitched] The debug suite can't be read: {error}");
        }
    }
}
