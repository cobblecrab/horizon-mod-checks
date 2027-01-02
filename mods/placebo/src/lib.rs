//! Placebo for Horizon: what the mods of Shadows_of_Fire share.
//!
//! - [`registry`]: things from the data packs' files, with their own tags; [`weighted`] and [`subtyped`] go with it
//! - [`mixes`] and [`gear`]: the two registries Placebo itself has
//! - [`cfg`]: the `.cfg` files, and [`place`] for a spot on the screen in one
//! - [`step`], [`effects`]: numbers, effects and attributes that files describe
//! - [`tasks`], [`anvil`], [`net`], [`xp`], [`cached`]: for the server and both sides
//! - [`text_list`], [`left`], [`color`], [`scroll`]: for the screen
//! - [`commands`] for `/placebo`
use mod_api::{
    ClientHost, ClientTickPostEvent, DataPackFilesEvent, DatapackSyncEvent, Flow, Hooks, HostSide, ItemTooltipEvent, LevelTickPostEvent,
    MouseScrollingEvent, PlayerLoggedInEvent, PlayerLoggedOutEvent, RegisterCommandsEvent, Registrar, RegistrationContext, RunModCommandEvent,
    ScreenMouseScrolledPreEvent, ServerAboutToStartEvent, ServerHost, ServerStartedEvent, ServerStoppedEvent, ServerTickEvent,
    ServerTickPhase, TagsUpdateCause, TagsUpdatedEvent,
};

pub mod anvil;
pub mod cached;
pub mod cfg;
mod clock;
pub mod color;
pub mod commands;
pub mod effects;
pub mod gear;
pub mod gson;
pub mod json;
pub mod left;
pub mod logging;
pub mod loot;
pub mod mixes;
pub mod net;
pub mod place;
pub mod registry;
pub mod scroll;
pub mod step;
pub mod subtyped;
pub mod tasks;
pub mod text_list;
pub mod weighted;
pub mod xp;

pub const ID: &str = "placebo";

/// `PlaceboConfig`. Nothing in the original asks for these two any more either.
fn settings(config: &mut cfg::Config) {
    config.title("Placebo Config");
    for (name, which) in [("Clear Generic Trades", "generic"), ("Clear Rare Trades", "rare")] {
        let comment = format!("If the {which} trade list will be cleared before datapack loaded trades are added.\nServer-authoritative.");
        config.boolean(name, "wandering_trader", false, &comment);
    }
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, context: &RegistrationContext) {
        logging::start();
        if let Some(folder) = cfg::game_folder(context) {
            let mut config = cfg::Config::open(&folder, ID);
            settings(&mut config);
            config.save_changes();
            let _ = commands::FOLDER.set(folder);
        }
        registry::register(&mixes::MIXES);
        registry::register(&gear::GEAR_SETS);
        net::register(registrar);
    }

    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.extend(commands::usages());
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        if commands::run(host, event.command) { Flow::Cancel } else { Flow::Continue }
    }

    /// The registries were read just before this (`src/game/data.rs`).
    fn data_pack_files(&self, _: &mut dyn ServerHost, event: &mut DataPackFilesEvent<'_>) {
        event.files.extend(mixes::files());
    }

    fn tags_updated(&self, _: HostSide, event: &mut TagsUpdatedEvent) {
        if matches!(event.cause, TagsUpdateCause::ServerDataLoad { .. }) {
            registry::publish();
        }
    }

    fn server_about_to_start(&self, _: &mut dyn ServerHost, _: &mut ServerAboutToStartEvent) {
        net::own_world(true);
    }

    fn server_started(&self, _: &mut dyn ServerHost, _: &mut ServerStartedEvent) {
        tasks::clear();
    }

    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        tasks::clear();
        net::own_world(false);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            tasks::tick(host);
        }
    }

    fn level_tick_post(&self, host: HostSide, event: &mut LevelTickPostEvent) {
        if let HostSide::Server(host) = host {
            anvil::tell(host, event.level);
        }
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        if let Some(player) = host.player(event.player) {
            net::joined(host, player);
        }
    }

    fn player_logged_out(&self, _: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        net::left(event.player);
    }

    fn datapack_sync(&self, host: &mut dyn ServerHost, event: &mut DatapackSyncEvent<'_>) {
        net::read_anew(host, event.player);
    }

    fn client_tick_post(&self, _: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        color::tick();
    }

    fn item_tooltip(&self, _: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        scroll::shown(event.stack.item());
    }

    fn screen_mouse_scrolled_pre(&self, _: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        if scroll::scrolled(event.scroll[1], event.modifiers) { Flow::Cancel } else { Flow::Continue }
    }

    fn mouse_scrolling(&self, _: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        if scroll::scrolled(event.scroll[1], event.modifiers) { Flow::Cancel } else { Flow::Continue }
    }
}
