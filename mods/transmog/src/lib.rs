//! Transmog for Horizon: a table that makes an item look like another one.
//!
//! What happens at a click in the table's window is in `table.rs`; `src/game` and `src/mixins` tie it to the game.
use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{
    ClientHost, ClientTickPostEvent, Config, ConfigKind, ConfigLoadingEvent, Hooks, HostSide, RegisterConfigsEvent,
    Registrar, RegistrationContext, ServerAboutToStartEvent, ServerHost, ServerStoppingEvent, SettingChangedEvent,
};

pub use block::{fuel_in, tidy};

#[macro_use]
mod say;
mod block;
pub mod fight;
mod gson;
pub mod looks;
pub mod open;
pub mod packs;
mod page;
pub mod settings;
pub mod solid;
mod spin;
pub mod table;
#[cfg(feature = "curios")]
mod worn;

pub const TABLE: &str = "transmog:transmogrification_table";
pub const MENU: &str = "transmog:transmog";
/// The item that makes another one invisible.
pub const NOTHING: &str = "transmog:void_fragment";
/// The part of an item that says what it looks like.
pub const LOOK: &str = "transmog:appearance_item";
/// What the tooltip doesn't tell about the item that another one looks like: `TransmogMenu.createTransmoggedItem`.
pub const HIDDEN_IN_THE_TOOLTIP: [&str; 5] = [
    "minecraft:unbreakable",
    "minecraft:attribute_modifiers",
    "minecraft:can_place_on",
    "minecraft:can_break",
    "minecraft:damage",
];

static STOPPING: AtomicBool = AtomicBool::new(false);

/// Whether the server is stopping. What is in an open table falls to the ground then.
pub fn stopping() -> bool {
    STOPPING.load(Ordering::Relaxed)
}

#[derive(Default)]
struct Transmog;

#[mod_api::horizon_mod]
impl Hooks for Transmog {
    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(page::ID, ConfigKind::Common, &page::default_text()).file(settings::FILE));
    }

    /// Only at the start. The original doesn't look at the file again while the game runs.
    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        page::loaded(host, event.config);
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let item = registrar.item_key(TABLE);
        let fragment = registrar.item_key(NOTHING);
        let entity = registrar.block_entity_type("transmog:transmog_station").blocks(&[TABLE]).build();
        registrar.item_part(item, block::TableItem);
        registrar.menu_part(MENU, block::Window);
        // Horizon attaches it to the block as well.
        registrar.block_entity_part(&entity, block::Table { fragment }).expect("the table's own type");
        page::register(registrar);
        #[cfg(feature = "curios")]
        worn::register();
    }

    fn component_types(&self, _: &RegistrationContext, event: &mut mod_api::ComponentTypesEvent<'_>) {
        event.types.push(LOOK.into());
    }

    fn server_about_to_start(&self, _: &mut dyn ServerHost, _: &mut ServerAboutToStartEvent) {
        STOPPING.store(false, Ordering::Relaxed);
    }

    fn server_stopping(&self, _: &mut dyn ServerHost, _: &mut ServerStoppingEvent) {
        STOPPING.store(true, Ordering::Relaxed);
    }

    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == page::ID {
            page::changed(host, event.key);
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        page::show(host);
        #[cfg(feature = "curios")]
        worn::learn(host);
        block::forget_gone();
        fight::tell_the_end();
    }
}

#[cfg(test)]
mod tests {
    use mod_api::__private::{RuleSchema, install_parts, mods};

    /// The game asks this at its start and stops with a message when something is registered twice or wrongly.
    #[test]
    fn the_game_takes_what_the_mod_registers() {
        let entry = mod_api::ModEntry::new("transmog", Box::new(super::Transmog));
        mod_api::testing::with_mods(vec![entry].into(), || {
            let rules = RuleSchema { category: &|_| true, position: &|_| None, rule_count: 0 };
            assert_eq!(install_parts(mods(), &rules, |_| true), Ok(()));
        });
    }
}
