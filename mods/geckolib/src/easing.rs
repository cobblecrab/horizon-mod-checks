//! How a movement goes from one keyframe to the next: `EasingType` of the original.
use crate::animation::Keyframe;
use crate::controller::ControllerState;
use crate::math::{MathValue, java_min, lerp};
use crate::java as jm;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

/// A curve of another mod: from the first easing argument and the way travelled (0 to 1) to the part of the movement that is done.
pub type CustomCurve = Arc<dyn Fn(Option<f64>, f64) -> f64 + Send + Sync>;

#[derive(Clone)]
pub enum EasingType {
    Curve(Curve, Side),
    CatmullRom,
    Custom(CustomCurve),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Linear,
    Step,
    Sine,
    Quadratic,
    Cubic,
    Power(i32),
    Exp,
    Circle,
    Back,
    Elastic,
    Bounce,
}

/// Where the curve bends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    In,
    Out,
    InOut,
}

/// `Math.PI / 2f` and the like: Java works these out as doubles.
const HALF: f64 = 2.0;

impl Curve {
    fn at(self, arg: Option<f64>, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::Step => step(arg, t),
            Self::Sine => 1.0 - jm::cos(t * PI / HALF),
            Self::Quadratic => t * t,
            Self::Cubic => t * t * t,
            Self::Power(n) => jm::pow(t, f64::from(n)),
            Self::Exp => jm::pow(2.0, 10.0 * (t - 1.0)),
            Self::Circle => 1.0 - (1.0 - t * t).sqrt(),
            Self::Back => {
                let n = arg.map_or(1.70158, |n| n * 1.70158);
                t * t * ((n + 1.0) * t - n)
            }
            Self::Elastic => 1.0 - jm::pow(jm::cos(t * PI / HALF), 3.0) * jm::cos(t * arg.unwrap_or(1.0) * PI),
            Self::Bounce => {
                let n = arg.unwrap_or(0.5);
                // The divisions are floats in Java, the rest doubles.
                let at = |f: f32| f64::from(f);
                let one = at(121.0 / 16.0) * t * t;
                let two = at(121.0 / 4.0) * n * jm::pow(t - at(6.0 / 11.0), 2.0) + 1.0 - n;
                let three = 121.0 * n * n * jm::pow(t - at(9.0 / 11.0), 2.0) + 1.0 - n * n;
                let four = 484.0 * n * n * n * jm::pow(t - at(10.5 / 11.0), 2.0) + 1.0 - n * n * n;
                java_min(java_min(one, two), java_min(three, four))
            }
        }
    }
}

/// In steps, 2 when nothing is said. Java stops the game at fewer than 2. Here it's 2 then.
fn step(arg: Option<f64>, t: f64) -> f64 {
    let steps = arg.map_or(2, |n| n as i32).max(2);
    if t < 0.0 {
        return 0.0;
    }
    let length = 1.0 / f64::from(steps);
    let last = f64::from(steps - 1) * length;
    if t > last {
        return last;
    }
    let (mut left, mut right) = (0, steps - 1);
    while right - left != 1 {
        let test = left + (right - left) / 2;
        if t >= f64::from(test) * length {
            left = test;
        } else {
            right = test;
        }
    }
    f64::from(left) * length
}

fn on_side(side: Side, curve: impl Fn(f64) -> f64, t: f64) -> f64 {
    match side {
        Side::In => curve(t),
        Side::Out => 1.0 - curve(1.0 - t),
        Side::InOut if t < 0.5 => curve(t * 2.0) / 2.0,
        Side::InOut => 1.0 - curve((1.0 - t) * 2.0) / 2.0,
    }
}

/// The formula the original uses when a spline has no neighbours to look at.
fn catmull_alone(n: f64) -> f64 {
    0.5 * (2.0 * (n + 1.0)
        + 2.0
        + (2.0 * n - 5.0 * (n + 1.0) + 4.0 * (n + 2.0) - (n + 3.0))
        + (3.0 * (n + 1.0) - n - 3.0 * (n + 2.0) + (n + 3.0)))
}

fn on_spline(d: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    0.5 * (2.0 * p1
        + (p2 - p0) * d
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * d * d
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * d * d * d)
}

static CUSTOM: LazyLock<RwLock<HashMap<String, EasingType>>> = LazyLock::new(RwLock::default);

impl EasingType {
    pub const LINEAR: Self = Self::Curve(Curve::Linear, Side::In);

    /// `EasingType.register`: a name that's taken keeps what it has.
    pub fn register(name: &str, curve: impl Fn(Option<f64>, f64) -> f64 + Send + Sync + 'static) {
        if Self::built_in(name).is_none() {
            let mut custom = CUSTOM.write().unwrap_or_else(PoisonError::into_inner);
            custom.entry(name.to_owned()).or_insert_with(|| Self::Custom(Arc::new(curve)));
        }
    }

    /// `EasingType.fromString`: a name nobody knows is linear.
    pub fn named(name: &str) -> Self {
        let name = name.to_lowercase();
        Self::built_in(&name)
            .or_else(|| CUSTOM.read().unwrap_or_else(PoisonError::into_inner).get(&name).cloned())
            .unwrap_or(Self::LINEAR)
    }

    fn built_in(name: &str) -> Option<Self> {
        match name {
            "linear" | "none" => return Some(Self::LINEAR),
            "step" => return Some(Self::Curve(Curve::Step, Side::In)),
            "catmullrom" => return Some(Self::CatmullRom),
            _ => {}
        }
        let (side, curve) = match name.strip_prefix("easeinout") {
            Some(curve) => (Side::InOut, curve),
            None => match name.strip_prefix("easeout") {
                Some(curve) => (Side::Out, curve),
                None => (Side::In, name.strip_prefix("easein")?),
            },
        };
        let curve = match curve {
            "sine" => Curve::Sine,
            "quad" => Curve::Quadratic,
            "cubic" => Curve::Cubic,
            "quart" => Curve::Power(4),
            // The original's slip: quint is to the 4th here, and to the 5th in the other two.
            "quint" if side == Side::In => Curve::Power(4),
            "quint" => Curve::Power(5),
            "expo" => Curve::Exp,
            "circ" => Curve::Circle,
            "back" => Curve::Back,
            "elastic" => Curve::Elastic,
            "bounce" => Curve::Bounce,
            _ => return None,
        };
        Some(Self::Curve(curve, side))
    }

    /// The value between `from` and `to`, `delta` of the way.
    pub fn apply(&self, args: &[MathValue], delta: f64, from: f64, to: f64, state: &ControllerState) -> f64 {
        if delta >= 1.0 {
            return to;
        }
        if let (Self::CatmullRom, [before, after, ..]) = (self, args) {
            let before = before.get(Some(state));
            return on_spline(delta, before, from, to, after.get(Some(state)));
        }
        let arg = args.first().map(|a| a.get(Some(state)));
        let done = match self {
            Self::Curve(curve, side) => on_side(*side, |t| curve.at(arg, t), delta),
            Self::CatmullRom => on_side(Side::InOut, catmull_alone, delta),
            Self::Custom(curve) => curve(arg, delta),
        };
        lerp(done, from, to)
    }

    /// A spline looks at the keyframes beside it: they become its arguments.
    pub(crate) fn fill_in_neighbours(frames: &mut [Keyframe]) {
        for i in 0..frames.len() {
            if matches!(frames[i].easing, Self::CatmullRom) {
                let before = if i == 0 { frames[i].from.clone() } else { frames[i - 1].to.clone() };
                let after = frames.get(i + 1).map_or_else(|| frames[i].to.clone(), |next| next.to.clone());
                frames[i].args = vec![before, after];
            }
        }
    }
}
