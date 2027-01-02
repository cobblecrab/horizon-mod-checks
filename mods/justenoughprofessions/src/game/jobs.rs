// The jobs a villager can have in this world: `crate::game::native_hooks::client_player_logging_in::fnr_justenoughprofessions`.
use ::mod_justenoughprofessions::jobs::{self, Job};

use super::Game;
use horizon_client::mobs::{villager::{professions::ResolvedProfessions, ProfessionState}, Mob};
use std::sync::{Arc, Mutex, PoisonError};

/// The jobs of the world the player is in.
static TABLE: Mutex<Option<Arc<ResolvedProfessions>>> = Mutex::new(None);

/// A villager made for a screen only knows a mod's job by its name, and is then drawn without the clothes of that job.
pub fn dress(mob: &mut Mob) {
    if matches!(mob.extra.profession, ProfessionState::Unresolved(_))
        && let Some(table) = &*TABLE.lock().unwrap_or_else(PoisonError::into_inner)
    {
        table.resolve_loaded(mob);
    }
}

/// Hands them over to the mod.
pub fn tell(game: &Game<'_>) {
    // On somebody else's server, the game's own table only has the jobs of Minecraft.
    let table = game.remote.as_ref().map_or_else(|| game.stations().professions.clone(), |remote| remote.professions.clone());
    *TABLE.lock().unwrap_or_else(PoisonError::into_inner) = Some(table.clone());
    jobs::set(table.entries().iter().filter_map(|job| {
        // Minecraft's own are named without "minecraft:".
        let id = if job.id.contains(':') { job.id.clone() } else { format!("minecraft:{}", job.id) };
        let sites = job.definition.as_ref()?.acquirable_poi.iter().map(|site| site.0.to_string()).collect();
        Some(Job { id, sites })
    }).collect());
}
