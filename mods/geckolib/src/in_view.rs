//! How many things are in view: `query.actor_count`. The original takes the length of the list that the game makes of them while it
//! gets a frame ready. So a mob gets how many came before it, and everything drawn after the mobs gets all of them.
use mod_api::{ClientHost, EntityRef};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

/// Nothing is counted until a formula asks.
static WANTED: AtomicBool = AtomicBool::new(false);
static LIST: Mutex<Option<Seen>> = Mutex::new(None);

/// What's in view in one frame.
#[derive(Default)]
pub struct Seen {
    /// In the order in which they came to the player: the order in which the original's game goes through them.
    pub list: Vec<u32>,
    pub player: u32,
}

pub(crate) fn want() {
    WANTED.store(true, Ordering::Relaxed);
}
/// Everything the player's game knew of in the last frame, in the order in which it came.
static ORDER: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The next one who asks counts again.
pub(crate) fn next_frame() {
    *LIST.lock().unwrap_or_else(PoisonError::into_inner) = None;
}
/// `count` is only used once in a frame, and not at all when no formula asks.
pub fn total(count: impl FnOnce() -> Seen) -> i32 {
    if !WANTED.load(Ordering::Relaxed) {
        return 0;
    }
    LIST.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(count).list.len() as i32
}
/// What a mob gets, and what somebody wears. `None` for what isn't in view, such as the player in their own inventory.
pub(crate) fn before(id: u32) -> Option<i32> {
    let seen = LIST.lock().unwrap_or_else(PoisonError::into_inner);
    seen.as_ref()?.list.iter().position(|other| *other == id).map(|at| at as i32)
}

/// What an item gets: as much as the one who holds it, or as what lies there. `seed` is the game's, made from their number and, when
/// somebody holds it, the place where it's held (`ItemModelResolver.updateForLiving`).
pub fn of_item(frame: &mut crate::render_state::Frame, display: mod_api::ItemDisplayContext, held: i32, seed: i32) {
    use mod_api::ItemDisplayContext as Place;
    let id = match display {
        Place::ThirdPersonLeftHand | Place::ThirdPersonRightHand | Place::Head => seed.wrapping_sub(held),
        // The original's game draws the hands when it has emptied its list.
        Place::FirstPersonLeftHand | Place::FirstPersonRightHand => {
            frame.visible_entities = 0;
            return;
        }
        Place::Gui => return,
        _ => seed,
    } as u32;
    let seen = LIST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(at) = seen.as_ref().and_then(|seen| {
        // The game draws the player as number 0.
        let id = if id == 0 { seen.player } else { id };
        seen.list.iter().position(|other| *other == id)
    }) {
        frame.visible_entities = at as i32;
    }
}

/// What there is, in the order in which it came. Of what came in the same frame, the player goes first and then the lowest number.
fn in_order(everything: &[u32], player: Option<u32>) -> Vec<u32> {
    let mut order = ORDER.lock().unwrap_or_else(PoisonError::into_inner);
    let now: HashSet<u32> = everything.iter().copied().collect();
    order.retain(|id| now.contains(id));
    let known: HashSet<u32> = order.iter().copied().collect();
    let mut new: Vec<u32> = now.difference(&known).copied().collect();
    new.sort_unstable_by_key(|id| (Some(*id) != player, *id));
    order.extend(new);
    order.clone()
}

/// Where the camera is, and what the game knows about what it sees.
pub struct View<'a> {
    /// The numbers of everything that the player's game knows of, the player too.
    pub everything: Vec<u32>,
    pub camera: [f64; 3],
    /// `Entity.getViewScale`.
    pub scale: f64,
    /// Whether a part of this box is in the picture.
    pub in_picture: &'a dyn Fn([f64; 3], [f64; 3]) -> bool,
    /// `isSectionCompiledAndVisible`, or outside of the world's height.
    pub section_shown: &'a dyn Fn([i32; 3]) -> bool,
    /// How wide and high a display is, and how far away it can be seen. `None` for anything else.
    pub display: &'a dyn Fn(u32) -> Option<[f64; 3]>,
    pub first_person: bool,
}

/// `Entity.shouldRenderAtSqrDistance`: how far away this kind can be seen. `size` is the mean of its box's sides.
fn range(kind: &str, size: f64, scale: f64) -> f64 {
    let at_least = |size: f64, or: f64| if size.is_nan() { or } else { size };
    match kind {
        "phantom" | "trident" => f64::INFINITY,
        "lightning_bolt" => 64.0 * scale,
        "item_frame" | "glow_item_frame" => 16.0 * 64.0 * scale,
        "leash_knot" => 32.0,
        "firework_rocket" | "fishing_bobber" => 64.0,
        "shulker_bullet" => 128.0,
        "armor_stand" => 64.0 * if size == 0.0 || size.is_nan() { 4.0 } else { size * 4.0 },
        "snowball" | "egg" | "ender_pearl" | "splash_potion" | "lingering_potion" | "experience_bottle" | "eye_of_ender" | "fireball"
        | "small_fireball" | "dragon_fireball" | "wither_skull" | "wind_charge" | "breeze_wind_charge" => 64.0 * at_least(size * 4.0, 4.0),
        "arrow" | "spectral_arrow" => 64.0 * scale * at_least(size * 10.0, 1.0),
        _ => 64.0 * scale * at_least(size, 1.0),
    }
}
/// The ones that aren't drawn right after they were thrown, when they're close to the camera.
fn thrown(kind: &str) -> bool {
    matches!(
        kind,
        "snowball" | "egg" | "ender_pearl" | "splash_potion" | "lingering_potion" | "experience_bottle" | "eye_of_ender" | "fireball" | "small_fireball" | "wind_charge"
    )
}

/// `LevelRenderer.extractVisibleEntities`.
pub fn count(host: &dyn ClientHost, view: &View<'_>) -> Seen {
    let camera = host.camera_entity();
    let player = host.local_player().map(EntityRef::from);
    let carries = player.and_then(|p| p.root_vehicle(host)).filter(|v| Some(*v) != player);
    let seen = |entity: &EntityRef| {
        let entity = *entity;
        let Some(at) = entity.position(host) else { return false };
        let kind = entity.kind(host).map(|kind| kind.id(host).to_string()).unwrap_or_default();
        let kind = kind.strip_prefix("minecraft:").unwrap_or(&kind);
        let around = |wide: f64, high: f64| [[at[0] - wide, at[1], at[2] - wide], [at[0] + wide, at[1] + high, at[2] + wide]];
        let display = (view.display)(entity.id());
        let [mut low, mut high] = display.map(|[wide, high, _]| around(wide / 2.0, high)).or_else(|| entity.bounding_box(host)).unwrap_or_else(|| if kind == "ender_dragon" { around(8.0, 8.0) } else { around(1.0, 2.0) });
        let size = (0..3).map(|i| high[i] - low[i]).sum::<f64>() / 3.0;
        let far = (0..3).map(|i| (at[i] - view.camera[i]).powi(2)).sum::<f64>();
        if thrown(kind) && far < 12.25 && entity.tick_count(host).is_some_and(|age| age < 2) {
            return false;
        }
        let grow = match kind {
            "sniffer" => [f64::from(0.6_f32); 3],
            "illusioner" => [3.0, 0.0, 3.0],
            _ => [0.0; 3],
        };
        if kind == "happy_ghast" {
            low[1] -= (high[1] - low[1]) / 2.0;
        }
        for i in 0..3 {
            low[i] -= grow[i] + 0.5;
            high[i] += grow[i] + 0.5;
        }
        let always = matches!(kind, "ender_dragon" | "fishing_bobber" | "lightning_bolt") || display.is_some_and(|[wide, high, _]| wide == 0.0 || high == 0.0);
        let range = display.map_or_else(|| range(kind, size, view.scale), |[_, _, range]| range * 64.0 * view.scale);
        let close = far < range.powi(2);
        let drawn = close && (always || (view.in_picture)(low, high));
        if !drawn && !(Some(entity) == carries) {
            return false;
        }
        if !(view.section_shown)(at.map(|v| v.floor() as i32)) {
            return false;
        }
        if Some(entity) == camera {
            return !view.first_person || host.living(entity).is_some_and(|l| l.is_sleeping(host) == Some(true));
        }
        // Somebody who looks out of a mob's eyes doesn't see their own body.
        Some(entity) != player || !host.local_player().is_some_and(|p| p.is_spectator(host) == Some(true))
    };
    let list = in_order(&view.everything, player.map(EntityRef::id)).iter().filter_map(|id| host.entity(*id)).filter(seen).map(EntityRef::id).collect();
    Seen { list, player: player.map_or(0, EntityRef::id) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_keep_the_order_in_which_they_came() {
        assert_eq!(in_order(&[9, 4, 30], Some(9)), [9, 4, 30]);
        assert_eq!(in_order(&[2, 30, 9], Some(9)), [9, 30, 2]);
        assert_eq!(in_order(&[4, 2, 30], Some(9)), [30, 2, 4]);
    }

    /// The numbers of `shouldRenderAtSqrDistance` in the original's game, at the usual distance setting.
    #[test]
    fn everything_has_its_own_distance() {
        assert_eq!(range("cow", 1.0, 1.0), 64.0);
        assert_eq!(range("arrow", 0.5, 2.0), 640.0);
        assert_eq!(range("snowball", 0.25, 2.0), 64.0);
        assert_eq!(range("armor_stand", 0.0, 1.0), 256.0);
        assert_eq!(range("cow", f64::NAN, 1.0), 64.0);
    }
}
