//! Molang, the small formula language animation files are written in: `loading/math` of the original.
mod parser;
mod value;

pub use parser::{MathParser, is_function_registered, register_function};
pub use value::{Actor, Node, Operator, Variable, VariableValue, set_actor_variable, set_variable_function, set_variable_value, variable_for};

/// A compiled formula or number.
pub type MathValue = std::sync::Arc<Node>;

/// `Mth.DEG_TO_RAD` and `Mth.RAD_TO_DEG`.
pub const DEG_TO_RAD: f32 = f32::from_bits(0x3c8e_fa35);
pub const RAD_TO_DEG: f32 = f32::from_bits(0x4265_2ee0);

/// `Mth.EPSILON`, as Java widens it.
pub const EPSILON: f64 = 1.0E-5_f32 as f64;

/// `MiscUtil.areFloatsEqual`.
pub fn nearly(a: f64, b: f64) -> bool {
    (a - b).abs() < EPSILON
}

/// `Mth.lerp`.
pub fn lerp(delta: f64, from: f64, to: f64) -> f64 {
    from + delta * (to - from)
}

/// `Mth.clamp`.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if value < min { min } else { java_min(value, max) }
}

/// `Mth.wrapDegrees`.
pub fn wrap_degrees(angle: f64) -> f64 {
    let mut angle = angle % 360.0;
    if angle >= 180.0 {
        angle -= 360.0;
    }
    if angle < -180.0 {
        angle += 360.0;
    }
    angle
}

/// `Math.min` and `Math.max`: not a number wins, and -0 is below 0.
pub fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}
pub fn java_max(a: f64, b: f64) -> f64 {
    -java_min(-a, -b)
}

/// `Mth.cos` of Minecraft 26.1.2: a table of 65536 sines, cut off to the place below.
pub fn table_cos(angle: f64) -> f32 {
    use std::sync::LazyLock;
    static SINES: LazyLock<Vec<f32>> =
        LazyLock::new(|| (0..65536).map(|i| crate::java::sin(f64::from(i) / 10430.378350470453) as f32).collect());
    SINES[((angle * 10430.378350470453 + 16384.0) as i64 & 65535) as usize]
}
