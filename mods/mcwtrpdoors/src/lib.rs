//! Macaw's Trapdoors for Horizon.
//!
//! The trapdoors themselves are data, written by tools/macaw/generate.py: in the original they do nothing that Minecraft's own
//! don't. This is the grey line below the names of the prints.
use mod_api::{ClientHost, Hooks, ItemTooltipEvent, Registrar, RegistrationContext};

#[cfg(test)]
mod files;
pub mod names;
mod told;

#[derive(Default)]
pub struct Trapdoors;

#[mod_api::horizon_mod]
impl Hooks for Trapdoors {
    /// Nothing changes here. Because the mod listens, Horizon lets the creative search look in what each item shows, as Java does.
    fn item_tooltip(&self, _: &dyn ClientHost, _: &mut ItemTooltipEvent<'_>) {}

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        told::register(registrar);
    }
}
