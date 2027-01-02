//! How the void fragment above a table turns: `TransmogrificationTableBlockEntity.rotationTick`.
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spin {
    before: f32,
    now: f32,
    to: f32,
    ticks: i32,
}

/// `MathUtils.angleWithinBounds`: the same angle between minus half a turn and half a turn.
fn within(angle: f32) -> f32 {
    let (angle, turn) = (f64::from(angle), 2.0 * PI);
    (angle - (angle / turn).round_ties_even() * turn) as f32
}

impl Spin {
    pub fn tick(&mut self) {
        self.before = self.now;
        self.now = within(self.now);
        self.to = within(self.to + 0.02);
        self.now += within(self.to - self.now) * 0.4;
        self.ticks += 1;
    }

    /// Its angle in radians, `partial` of the way to the next tick.
    pub fn angle(&self, partial: f32) -> f32 {
        self.before + within(self.now - self.before) * partial
    }

    /// How far it hangs above the table's own height.
    pub fn height(&self, partial: f32) -> f32 {
        0.1 + ((self.ticks as f32 + partial) * 0.1).sin() * 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_turns_on_without_a_jump() {
        let mut spin = Spin::default();
        for _ in 0..1000 {
            let last = spin.angle(1.0);
            spin.tick();
            assert!(within(spin.angle(0.0) - last).abs() < 1e-5);
            assert!((0.0..=0.0201).contains(&within(spin.angle(1.0) - spin.angle(0.0))));
        }
        // It runs three hundredths behind where it is going.
        assert!((within(spin.to - spin.now) - 0.03).abs() < 1e-4);
    }

    #[test]
    fn it_floats_up_and_down_a_little() {
        assert_eq!(Spin::default().height(0.0), 0.1);
        let mut spin = Spin::default();
        for _ in 0..200 {
            spin.tick();
            assert!((0.09..=0.11).contains(&spin.height(0.5)));
        }
    }
}
