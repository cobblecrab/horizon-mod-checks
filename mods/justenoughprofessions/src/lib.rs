//! Just Enough Professions, rebuilt for Horizon: a page in JEI with the block that gives a villager each job.
pub mod jobs;
mod page;
mod villager;
mod words;

use mod_api::*;

#[derive(Default)]
struct JustEnoughProfessions;

#[mod_api::horizon_mod]
impl Hooks for JustEnoughProfessions {
    fn register(&self, _: &mut dyn Registrar, _: &RegistrationContext) {
        jei::api::register_plugin(page::Professions);
    }
    /// `onLevelUnload`: also when the player goes to another dimension.
    fn client_level_unload(&self, _: &mut dyn ClientHost, _: &mut ClientLevelUnloadEvent<'_>) {
        villager::forget();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn horizon_can_load_it() {
        assert_eq!(mod_api::__private::client_requirement("justenoughprofessions"), None);
    }
}
