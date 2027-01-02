//! `WiredFence` and `StoneWiredFence`: what comes into their block hurts itself, as at a cactus but twice as much.
use mod_api::{BlockPart, EntityInsideEvent, LevelRandomHost, ServerHost};
use std::cell::RefCell;

thread_local! {
    /// Who touched one while this world, or this region of it, had its tick, as often as they did. Horizon lets a block hurt with a
    /// damage of no kind only, which goes through armour, so the hurting waits for the end of that tick, where it can be that of a
    /// cactus. Each region has its tick on one thread from start to finish, so it never sees what another one wrote down.
    static PRICKED: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// As much as the original's.
pub const HURTS: f32 = 2.0;

/// Who touched one in this tick. The mixin `wired_mobs` takes the mobs out, just before `hurt`.
pub fn pricked() -> Vec<u32> {
    PRICKED.take()
}

pub fn prick_later(others: Vec<u32>) {
    PRICKED.set(others);
}

pub fn hurt(host: &mut dyn ServerHost) {
    for id in PRICKED.take() {
        if let Some(entity) = host.entity(id) {
            let _ = entity.hurt(host, "minecraft:cactus", HURTS, None, None);
        }
    }
}

pub struct Wired;

#[mod_api::horizon_part]
impl BlockPart for Wired {
    fn entity_inside(&self, host: &mut dyn LevelRandomHost, event: &mut EntityInsideEvent<'_>) {
        if !host.is_client_side()
            && let Ok(id) = u32::try_from(event.entity)
        {
            PRICKED.with_borrow_mut(|all| all.push(id));
        }
    }
}
