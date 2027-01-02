//! Java's arithmetic, to the last digit. Horizon's checks also build a mod for WebAssembly, where only the slower twin exists that Java
//! calls `StrictMath`; GeckoLib itself never runs there.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use mod_api::java_math::{acos, asin, atan, atan2, cos, exp, log, pow, round, sin};
#[cfg(target_arch = "wasm32")]
pub(crate) use mod_api::strict_math::{acos, asin, atan, atan2, cos, exp, log, pow, sin};
/// `Math.round`.
#[cfg(target_arch = "wasm32")]
pub(crate) fn round(x: f64) -> i64 {
    let below = x.floor();
    (if x - below >= 0.5 { below + 1.0 } else { below }) as i64
}
