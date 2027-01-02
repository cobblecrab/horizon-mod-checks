//! `EnchantmentUtils`: a player's experience as one number.
use mod_api::{Host, PlayerRef, ServerHost};

use crate::gear::uuid_text;

/// What it takes to go from the level before `level` to `level`.
pub fn for_level(level: i32) -> i32 {
    match level {
        0 => 0,
        31.. => 112 + (level - 31) * 9,
        16.. => 37 + (level - 16) * 5,
        _ => 7 + (level - 1) * 2,
    }
}

/// Everything it takes to get from nothing to `level`.
pub fn total(level: i32) -> i32 {
    (1..=level).map(for_level).sum()
}

/// The level somebody with this much experience has.
pub fn level(mut experience: i32) -> i32 {
    let mut level = 0;
    while experience >= for_level(level + 1) {
        level += 1;
        experience -= for_level(level);
    }
    level
}

/// `exp += progress * …` in Java makes a float of all of it, and then a whole number again.
fn together(level: i32, progress: f32) -> i32 {
    (total(level) as f32 + progress * for_level(level + 1) as f32) as i32
}

pub fn of(host: &dyn Host, player: PlayerRef) -> i32 {
    player.experience(host).map_or(0, |has| together(has.level, has.progress))
}

/// `chargeExperience`: takes `cost` from the player when they have it.
pub fn charge(host: &mut dyn ServerHost, player: PlayerRef, cost: i32) -> bool {
    let has = of(host, player);
    if has < cost {
        return false;
    }
    // `giveExperiencePoints`, which also counts for the score. A mod can only give, not take. An id counts as any entity, which
    // `experience` doesn't take.
    let uuid = uuid_text(player.uuid());
    if cost != 0 && !host.commands().run_command(&format!("execute as {uuid} run experience add @s {} points", -i64::from(cost))) {
        return false;
    }
    // The bar of somebody who paid everything can be left with a bit too small to see.
    if of(host, player) <= 0 && player.experience(host).is_some_and(|has| has.progress != 0.0) {
        host.commands().run_command(&format!("execute as {uuid} run experience set @s 0 points"));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_cost_what_minecraft_asks() {
        assert_eq!([1, 2, 15, 16, 17, 30, 31, 32].map(for_level), [7, 9, 35, 37, 42, 107, 112, 121]);
        assert_eq!([0, 1, 16, 30, 31].map(total), [0, 7, 352, 1395, 1507]);
        for experience in 0..3000 {
            let level = level(experience);
            assert!(total(level) <= experience && experience < total(level + 1));
        }
        assert_eq!(together(30, 0.5), 1451);
    }
}
