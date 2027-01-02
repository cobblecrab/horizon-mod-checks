// Where a box is in this mod's fences that hurt. Boats, minecarts, crystals and orbs aren't told to a mod's blocks by Horizon.
// And the hurting of mobs, which costs a mod far more when it does it by itself.
use horizon_client::mobs::{Damage, DamageKind, MobEvent, Species, Who};
use horizon_core::geometry::Aabb;
use std::collections::HashMap;

use super::super::Game;

/// The hurting blocks a box less 1e-5 is in, each once, as `Entity.checkInsideBlocks` visits them.
pub(in crate::game) fn wires(game: &Game<'_>, bounds: Aabb) -> impl Iterator<Item = [i32; 3]> {
    let e = f64::from(1.0e-5_f32);
    let (lo, hi) = (bounds.min_position(), bounds.max_position());
    let [xs, ys, zs] = [(lo.x, hi.x), (lo.y, hi.y), (lo.z, hi.z)].map(|(lo, hi)| (lo + e).floor() as i32..=(hi - e).floor() as i32);
    let facts = game.res.facts();
    xs.flat_map(move |x| ys.clone().map(move |y| (x, y))).flat_map(move |(x, y)| zs.clone().map(move |z| [x, y, z])).filter(move |&[x, y, z]| {
        let block = facts.get(game.world.block(x, y, z));
        block.name.strip_prefix("mcwfences:").is_some_and(|name| name.ends_with("_wired_fence") || name.ends_with("cheval_de_frise"))
    })
}

/// Hurts those of `ids` that are mobs, as a mod's `hurt` does (`Game::command_damage_mob`), and gives back the others. That one looks
/// through all mobs of the world a few times for each hurt, so with many animals in the wires a tick took long. This looks once.
pub(in crate::game) fn prick(game: &mut Game<'_>, ids: Vec<u32>, amount: f32) -> Vec<u32> {
    if ids.is_empty() {
        return ids;
    }
    let places: HashMap<u32, usize> = game.mobs.iter().enumerate().map(|(place, mob)| (mob.id, place)).collect();
    let attack = game.entity_attack(None, None);
    game.with_attack(attack, |game| ids.into_iter().filter(|id| !places.get(id).is_some_and(|&place| prick_one(game, place, *id, amount))).collect())
}

/// Whether the mob is still at its place in the list. What a hurt can start (help for a zombie) only adds to the end.
fn prick_one(game: &mut Game<'_>, place: usize, id: u32, amount: f32) -> bool {
    let attack = game.combat.attack();
    let Some(mob) = game.mobs.get_mut(place).filter(|mob| mob.id == id) else { return false };
    let (queued, health) = (mob.outbox.len(), mob.health);
    let hurt = mob.damage(crate::game::entity::damage_level_of!(game, attack), amount, Damage::of(DamageKind::Cactus));
    mob.dealt_resisted = 0;
    mob.dealt_absorbed = 0;
    let (species, changed) = (mob.species(), hurt && mob.health != health);
    let help = if hurt { asked_for_help(&mut mob.outbox, queued) } else { Vec::new() };
    if species == Species::Creaking {
        game.settle_creaking_hurt(id);
    }
    if changed {
        game.mob_damage_event(id);
    }
    for (caller, target) in help {
        game.call_reinforcements(caller, target);
    }
    if matches!(species, Species::Enderman | Species::Shulker)
        && let Err(e) = game.settle_hurt_teleports()
    {
        log::warn!("mcwfences: a teleport from the wire: {e}");
    }
    true
}

/// The zombies that called for help since there were `queued` events.
fn asked_for_help(events: &mut Vec<MobEvent>, queued: usize) -> Vec<(u32, Who)> {
    let (mut asked, mut index) = (Vec::new(), 0);
    events.retain(|event| {
        index += 1;
        match event {
            MobEvent::Reinforcements { mob, target } if index > queued => {
                asked.push((*mob, *target));
                false
            }
            _ => true,
        }
    });
    asked
}
