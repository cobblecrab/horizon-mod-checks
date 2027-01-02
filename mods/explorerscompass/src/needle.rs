//! Where the needle points (`ExplorersCompassAngleState`). All compasses share one wobble, as in the original.
//! Shares its code with our Nature's Compass, by the same maker, which had it first.
use crate::java::turn;

/// `NeedleDirectionHelper.standardWobbler(0.8F)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Needle {
    rotation: f32,
    speed: f32,
    tick: i64,
}

/// Who holds the compass.
#[derive(Clone, Copy, Debug)]
pub struct Holder {
    pub at: [f64; 3],
    /// `getVisualRotationYInDegrees`.
    pub yaw: f32,
    pub living: bool,
    /// This game's own player, in a world that isn't frozen.
    pub own: bool,
}

impl Needle {
    pub const fn new() -> Self {
        Self { rotation: 0.0, speed: 0.0, tick: 0 }
    }

    fn update(&mut self, tick: i64, target: impl FnOnce() -> f32) {
        if self.tick == tick {
            return;
        }
        self.tick = tick;
        let way = turn(target() - self.rotation + 0.5) - 0.5;
        self.speed += way * 0.1;
        self.speed *= 0.8;
        self.rotation = turn(self.rotation + self.speed);
    }

    /// `target` is the block it points to, None when that is in another dimension.
    pub fn angle(&mut self, holder: Holder, target: Option<[i32; 3]>, tick: i64, seed: i32, random: impl FnOnce() -> f32) -> f32 {
        let target = target.map(|at| at.map(|c| f64::from(c) + 0.5)).filter(|at| {
            let far: f64 = at.iter().zip(holder.at).map(|(a, b)| (a - b) * (a - b)).sum();
            far >= f64::from(1.0e-5_f32)
        });
        let Some(target) = target.filter(|_| holder.living) else {
            self.update(tick, random);
            return turn(self.rotation + seed.wrapping_mul(1_327_217_883) as f32 / 2.147_483_6e9);
        };
        let round = f64::from(std::f32::consts::TAU);
        let to = ((target[2] - holder.at[2]).atan2(target[0] - holder.at[0]) / round) as f32;
        let looks = turn(holder.yaw / 360.0);
        if holder.own {
            self.update(tick, || 0.5 - (looks - 0.25));
            turn(to + self.rotation)
        } else {
            turn(0.5 - (looks - 0.25 - to))
        }
    }
}

/// Whether what the game draws an item for is alive. A shelf has no name here.
pub fn lives(kind: &str) -> bool {
    !matches!(
        kind.trim_start_matches("minecraft:"),
        "" | "item"
            | "item_frame"
            | "glow_item_frame"
            | "item_display"
            | "ominous_item_spawner"
            | "eye_of_ender"
            | "snowball"
            | "egg"
            | "ender_pearl"
            | "experience_bottle"
            | "potion"
            | "splash_potion"
            | "lingering_potion"
            | "fireball"
            | "small_fireball"
            | "firework_rocket"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: Holder = Holder { at: [0.5, 64.0, 0.5], yaw: 0.0, living: true, own: false };

    fn near(a: f32, b: f32) -> bool {
        let off = turn(a - b);
        off.min(1.0 - off) < 1e-3
    }

    /// Looking south (yaw 0), something to the south is straight ahead: picture 16 of 32 is 0.
    #[test]
    fn points_where_the_place_is() {
        let mut needle = Needle::new();
        for (target, angle) in [([0, 0, 1000], 0.0), ([-1000, 0, 0], 0.25), ([0, 0, -1000], 0.5), ([1000, 0, 0], 0.75)] {
            let angle_now = needle.angle(STILL, Some(target), 1, 0, || 0.0);
            assert!(near(angle_now, angle), "{target:?}: {angle_now}");
            let turned = Holder { yaw: 90.0, ..STILL };
            let angle_now = needle.angle(turned, Some(target), 1, 0, || 0.0);
            assert!(near(angle_now, angle - 0.25), "{target:?} turned: {angle_now}");
        }
    }

    #[test]
    fn your_own_settles_after_wobbling() {
        let mut needle = Needle::new();
        let own = Holder { own: true, ..STILL };
        let first = needle.angle(own, Some([0, 0, 1000]), 1, 0, || 0.0);
        assert!(!near(first, 0.0), "it moves there slowly: {first}");
        // The same tick again doesn't move it.
        assert_eq!(first, needle.angle(own, Some([0, 0, 1000]), 1, 0, || 0.0));
        let last = (2..200).map(|tick| needle.angle(own, Some([0, 0, 1000]), tick, 0, || 0.0)).last().unwrap();
        assert!(near(last, 0.0), "{last}");
    }

    #[test]
    fn spins_where_it_has_nothing_to_point_to() {
        let mut needle = Needle::new();
        let mut spin = 0.0;
        let mut angles = Vec::new();
        for tick in 1..20 {
            spin += 0.37;
            let frame = Holder { living: false, ..STILL };
            angles.push(needle.angle(frame, Some([0, 0, 1000]), tick, 0, || turn(spin)));
        }
        assert!(angles.windows(2).any(|pair| !near(pair[0], pair[1])));
        // Two in the same place don't point the same way.
        let one = needle.angle(STILL, None, 19, 1, || 0.0);
        let other = needle.angle(STILL, None, 19, 2, || 0.0);
        assert!(!near(one, other));
    }

    #[test]
    fn only_the_living_carry_it() {
        for kind in ["minecraft:player", "minecraft:armor_stand", "minecraft:fox", "othermod:troll"] {
            assert!(lives(kind), "{kind}");
        }
        for kind in ["minecraft:item", "minecraft:item_frame", "minecraft:glow_item_frame", ""] {
            assert!(!lives(kind), "{kind}");
        }
    }
}
