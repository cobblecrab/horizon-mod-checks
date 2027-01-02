//! Ranged Pumps for Horizon: a pump that empties all the liquid around it.
//!
//! The rules live in `pump.rs`, free of the game, so they can be tested. `game.rs` connects them to the game, and this file
//! answers the game's questions.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use mod_api::{
    BlockEntityEvent, BlockEntityPart, BlockEntityTicksEvent, BlockPart,
    Compound, Config, ConfigFile, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, FLUIDS, Flow, Hooks, Host, HostSide,
    InteractionResult, LevelSide, LogicalSide, RegisterConfigsEvent, Registrar, RegistrationContext, ScheduledTaskEvent,
    ServerHost, UseItemOnBlockEvent, UsePhase, UseWithoutItemEvent,
};

use config_file::{Folder, Shared};
use pump::{Pump, Scan};

#[macro_use]
mod say;
pub mod config_file;
#[allow(dead_code)]
mod energy_store;
mod errands;
pub mod game;
pub mod pump;
pub mod settings;

pub const MOD_ID: &str = "rangedpumps";
pub const PUMP: &str = "rangedpumps:pump";

/// The settings file: one in the config folder for all worlds, or a world's own copy.
const FILE: &str = "rangedpumps-server.toml";

/// The folder of the world being played, told by the mixin `which_world` when its configs load.
static WORLD: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn world_opens(folder: &Path) {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(folder.to_owned());
}

/// The folder with the world's own copy of the settings file, when it has one. Horizon reads it for a mod, but has no
/// way to write it.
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
            say!("[{MOD_ID}] couldn't save {}: {error}", file.display());
        }
    }
    fn delete(&self, name: &str) {
        if let Err(error) = std::fs::remove_file(self.0.join(name)) {
            say!("[{MOD_ID}] couldn't delete {name}: {error}");
        }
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
    let (settings, checked) = settings::parse(&config.text);
    settings::set(settings);
    WAKE_UNTIL.store(START.elapsed().as_millis() as u64 + WAKE_FOR, Ordering::Release);
    let own = own_copy();
    let own = own.as_deref().map(OwnFolder);
    let shared = Shared { mod_id: MOD_ID, files };
    let folder = own.as_ref().map_or(&shared as &dyn Folder, |own| own);
    config_file::put_right(folder, MOD_ID, FILE, &config.text, &checked);
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);
/// Until when every thread wakes its sleeping pumps, in milliseconds since `START`: new settings can give them work.
static WAKE_UNTIL: AtomicU64 = AtomicU64::new(0);
/// Long enough for every thread to have a tick, also when the server is very late.
const WAKE_FOR: u64 = 10_000;

/// Asked by the mixin `wake_pumps` before each round over the machines.
pub fn settings_are_new() -> bool {
    let until = WAKE_UNTIL.load(Ordering::Acquire);
    until != 0 && START.elapsed().as_millis() as u64 <= until
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(MOD_ID, ConfigKind::Server, settings::DEFAULT_TEXT));
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let block = registrar.block_key(PUMP);
        let kind = registrar.block_entity_type("pump").blocks(&["pump"]).build();
        // Horizon attaches it to the block as well.
        if let Err(error) = registrar.block_entity_part(&kind, Machine) {
            say!("[{MOD_ID}] {error:?}");
        }
        energy_store::offer(registrar, &block, &kind, game::power, |_, _, _| {});
        registrar.block_entity_capability(&FLUIDS, &kind, |_, at| Some(Box::new(game::Outlet(at))));
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        loaded(host, event.config);
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        loaded(host, event.config);
    }

    fn scheduled_task(&self, host: &mut dyn ServerHost, event: &mut ScheduledTaskEvent<'_>) {
        if event.owner == MOD_ID {
            errands::run(host, event.token);
        }
    }

    /// A player's own game says at once that a pump was used, so that the arm swings and nothing is placed. The server tells
    /// the rest.
    fn use_item_on_block(&self, host: HostSide, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        let click = event.click;
        let HostSide::Client(host) = host else { return Flow::Continue };
        if click.side != LogicalSide::Client || event.phase != UsePhase::Block {
            return Flow::Continue;
        }
        let level = host.player(click.player).and_then(|player| player.entity().level(host));
        let state = level.and_then(|level| level.block_state(host, click.pos));
        if state.is_none_or(|state| state.block().id(host) != PUMP) {
            return Flow::Continue;
        }
        *event.cancellation_result = InteractionResult::Success;
        event.cancelled = true;
        Flow::Cancel
    }
}

/// The pump: its block, and what it keeps and does.
struct Machine;

#[mod_api::horizon_part]
impl BlockPart for Machine {
    fn use_without_item(&self, host: &mut dyn ServerHost, event: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let player = host.player(event.click.player)?;
        let level = player.entity().level(host)?;
        for line in game::message(host, level, event.click.pos).into_iter().flatten() {
            if let Err(error) = player.tell(host, line) {
                say!("[{MOD_ID}] couldn't tell a player: {error:?}");
            }
        }
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Machine {
    fn block_entity(&self, _: LevelSide, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        let mut saved = Compound::new();
        Pump { energy: 0, tank: None, scan: Scan::START }.write(&mut saved, &mut vec![]);
        Some(saved)
    }

    /// What it does then is in `loops/pumps.rs`.
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }
}

#[cfg(test)]
mod tests;
