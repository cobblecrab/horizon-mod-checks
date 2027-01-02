//! What the original's game thinks is the largest and the smallest number of a density function. `mix` gives it the smaller of
//! its two largest numbers. The game's `max` doesn't ask its second function where the first is above that, so there the land
//! differs from what `mix` really says. The new game has no such numbers to get wrong, so those `max` and `min` are written out.
use serde_json::{Value, json};

use crate::density::{at_least, just_above, once};
use crate::json::{full, ours};
use crate::world::World;

/// On the game's `lerp` that stands for `mix`, and on what stands for a `max` or `min` that such a one is in.
pub const MIX: &str = "lithostitched_mix";
/// On the product that stands for `sqrt`.
pub const ROOT: &str = "lithostitched_root";

type Span = (f64, f64);

/// Every `max` and `min` in here that the original works out with a wrong number, as it does.
pub fn mistakes(world: &mut World, value: &Value) -> Value {
    match value {
        Value::Array(list) => Value::Array(list.iter().map(|one| mistakes(world, one)).collect()),
        Value::Object(fields) => {
            let mut new = fields.clone();
            for (key, inner) in &mut new {
                if !matches!(key.as_str(), "type" | "noise" | "config") {
                    *inner = mistakes(world, inner);
                }
            }
            let new = Value::Object(new);
            short(world, &new).unwrap_or(new)
        }
        other => other.clone(),
    }
}

fn short(world: &mut World, value: &Value) -> Option<Value> {
    let kind = value["type"].as_str().map(full)?;
    let most = match kind.as_str() {
        "minecraft:max" => true,
        "minecraft:min" => false,
        _ => return None,
    };
    let (thought, right) = (span(world, &value["right"], true, 0)?, span(world, &value["right"], false, 0)?);
    let (from, to) = match most {
        true if thought.1 < right.1 && thought.1 < 1e6 => (just_above(thought.1), 1e6),
        false if thought.0 > right.0 && thought.0 > -1e6 => (-1e6, at_least(thought.0)),
        _ => return None,
    };
    let first = once(value["left"].clone());
    let (mut whole, left) = (value.clone(), first.clone());
    whole["left"] = first;
    Some(json!({
        "type": "minecraft:range_choice",
        "input": left,
        "min_inclusive": from,
        "max_exclusive": to,
        "when_in_range": left,
        "when_out_of_range": whole,
        MIX: true,
    }))
}

/// The smallest and the largest number as the original's game counts them, with the mistake of `mix` or without. `None` where we
/// don't know them.
fn span(world: &mut World, value: &Value, wrong: bool, depth: usize) -> Option<Span> {
    if depth > 64 {
        return None;
    }
    let fields = match value {
        Value::Number(number) => return number.as_f64().map(|number| (number, number)),
        Value::String(name) => {
            let inside = world.get("densities", name).cloned()?;
            return span(world, &inside, wrong, depth + 1);
        }
        Value::Object(fields) => fields,
        _ => return None,
    };
    let kind = fields.get("type")?.as_str()?;
    let number = |key: &str| fields.get(key).and_then(Value::as_f64);
    let marked = |key: &str| fields.contains_key(key);
    let mut of = |key: &str| span(world, fields.get(key)?, wrong, depth + 1);
    let both = |a: Span, b: Span| (a.0.min(b.0), a.1.max(b.1));
    if let Some(name) = ours(kind) {
        return Some(match name {
            "sin" | "cos" | "fast_noise" => (-1.0, 1.0),
            "shift" => of("input")?,
            "axis" if value["axis"] == "y" => (-4064.0, 4064.0),
            "axis" => (-f64::MAX, f64::MAX),
            "cellular" => (value["condition"]["fallback_value"].as_f64().unwrap_or(0.0).min(0.0), f64::from(i32::MAX)),
            _ => return None,
        });
    }
    let kind = full(kind);
    Some(match kind.strip_prefix("minecraft:")? {
        "cache" | "interpolated" | "upscale" | "slice" => of("input")?,
        "lerp" => {
            let (first, second) = (of("first")?, of("second")?);
            let right = both(first, second);
            if wrong && marked(MIX) { (right.0, first.1.min(second.1)) } else { right }
        }
        "range_choice" if marked(MIX) => of("when_out_of_range")?,
        "range_choice" => both(of("when_in_range")?, of("when_out_of_range")?),
        "interval_select" => {
            let list = fields.get("functions")?.as_array()?;
            let spans = list.iter().map(|one| span(world, one, wrong, depth + 1)).collect::<Option<Vec<_>>>()?;
            spans.into_iter().reduce(both)?
        }
        "clamp" => (number("min")?, number("max")?),
        "gradient" => (number("from_value")?.min(number("to_value")?), number("from_value")?.max(number("to_value")?)),
        "noise" => {
            let most = noise(world, fields.get("noise")?)?;
            (-most, most)
        }
        "shift" | "shift_a" | "shift_b" => {
            let most = noise(world, fields.get("noise")?)? * 4.0;
            (-most, most)
        }
        "blend_alpha" => (1.0, 1.0),
        "blend_offset" => (0.0, 0.0),
        "blend_density" | "beardifier" => (f64::NEG_INFINITY, f64::INFINITY),
        "end_outer_islands" => (-0.84375, 0.5625),
        "add" => sum(of("left")?, of("right")?),
        "sub" => sum(of("left")?, negated(of("right")?)),
        "mul" if marked(ROOT) => {
            let root = |number: f64| number.signum() * number.abs().sqrt();
            let input = span(world, &value["left"]["input"], wrong, depth + 1)?;
            (root(input.0), root(input.1))
        }
        "mul" => product(of("left")?, of("right")?),
        "min" => {
            let (left, right) = (of("left")?, of("right")?);
            (left.0.min(right.0), left.1.min(right.1))
        }
        "max" => {
            let (left, right) = (of("left")?, of("right")?);
            (left.0.max(right.0), left.1.max(right.1))
        }
        "negate" => negated(of("input")?),
        "abs" => grown(of("input")?, f64::abs),
        "square" => grown(of("input")?, |number| number * number),
        "reciprocal" => {
            let input = of("input")?;
            if input.0 < 0.0 && input.1 > 0.0 { (f64::NEG_INFINITY, f64::INFINITY) } else { (1.0 / input.1, 1.0 / input.0) }
        }
        name @ ("ceil" | "cube" | "floor" | "half_negative" | "quarter_negative" | "squeeze") => {
            let change = |number: f64| match name {
                "ceil" => number.ceil(),
                "cube" => number * number * number,
                "floor" => number.floor(),
                "half_negative" if number <= 0.0 => number * 0.5,
                "quarter_negative" if number <= 0.0 => number * 0.25,
                "squeeze" => {
                    let near = number.clamp(-1.0, 1.0);
                    near / 2.0 - near * near * near / 24.0
                }
                _ => number,
            };
            let input = of("input")?;
            (change(input.0), change(input.1))
        }
        _ => return None,
    })
}

fn sum(a: Span, b: Span) -> Span {
    (a.0 + b.0, a.1 + b.1)
}

fn negated(a: Span) -> Span {
    (-a.1, -a.0)
}

/// The game takes the sizes of both ends, but nought for the smallest where the input goes below it.
fn grown(a: Span, change: impl Fn(f64) -> f64) -> Span {
    (a.0.max(0.0), change(a.0).max(change(a.1)))
}

fn product(a: Span, b: Span) -> Span {
    if a.0 > 0.0 && b.0 > 0.0 {
        (a.0 * b.0, a.1 * b.1)
    } else if a.1 < 0.0 && b.1 < 0.0 {
        (a.1 * b.1, a.0 * b.0)
    } else {
        ((a.0 * b.1).min(a.1 * b.0), (a.0 * b.0).max(a.1 * b.1))
    }
}

/// `NormalNoise.maxValue`: twice two for each octave.
fn noise(world: &mut World, noise: &Value) -> Option<f64> {
    let noise = match noise {
        Value::String(name) => world.get("noises", name).cloned()?,
        written => written.clone(),
    };
    if noise.get("normalization").is_some() {
        return None;
    }
    let count = noise.get("octave_count").map_or(Some(1), Value::as_i64)?;
    let mut size = noise.get("base_amplitude").map_or(Some(1.0), Value::as_f64)?.abs();
    size *= 2f64.powi(count as i32 - 1) / (2f64.powi(count as i32) - 1.0);
    let (mut sum, mut squares) = (0.0, 0.0);
    for octave in 0..usize::try_from(count).ok()? {
        let part = size * noise["amplitude_modifiers"].get(octave).map_or(Some(1.0), Value::as_f64)?.abs();
        sum += part;
        squares += part * part;
        size /= 2.0;
    }
    // How far the game's noise is from nought on average.
    let factor = sum / 3.0 / (0.270_224_783_124_521_1 * squares.sqrt() * 2f64.sqrt());
    Some(if sum == 0.0 { 0.0 } else { 4.0 * factor * sum })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::density::compile_all;
    use crate::world::tests::world;

    fn made(right: Value, kind: &str) -> Value {
        let mut world = world(&[
            ("densities", "a:mix", json!({"type": "lithostitched:mix", "input": 0.5, "argument1": -1.0, "argument2": 1.0})),
            ("densities", "a:all", json!({"type": kind, "left": "a:left", "right": right})),
            ("densities", "a:left", json!({"type": "blend_offset"})),
            ("noises", "a:noise", json!({"base_octave": -3, "base_amplitude": 0.955388882960065})),
        ]);
        compile_all(&mut world);
        world.get("densities", "a:all").unwrap().clone()
    }

    #[test]
    fn a_mix_as_the_second_one_hides_what_is_above() {
        let all = made(json!("a:mix"), "minecraft:max");
        assert_eq!(all["type"], "minecraft:range_choice");
        assert_eq!((&all["min_inclusive"], &all["max_exclusive"]), (&json!(just_above(-1.0)), &json!(1e6)));
        assert_eq!((&all["when_out_of_range"]["type"], &all["when_out_of_range"]["right"]), (&json!("minecraft:max"), &json!("a:mix")));
        // Its smallest number is right.
        assert_eq!(made(json!("a:mix"), "minecraft:min")["type"], "minecraft:min");
        let other = made(json!({"type": "minecraft:mul", "left": -2.0, "right": "a:mix"}), "minecraft:min");
        assert_eq!((&other["type"], &other["max_exclusive"]), (&json!("minecraft:range_choice"), &json!(2.0)));
        // Both ends of what is in it are the same, or we can't tell.
        let mix = |one: Value, two: Value| json!({"type": "lithostitched:mix", "input": 0.5, "argument1": one, "argument2": two});
        assert_eq!(made(mix(json!(2.0), json!(2.0)), "max")["type"], "max");
        assert_eq!(made(mix(json!({"type": "spline"}), json!(2.0)), "max")["type"], "max");
        // The game's own do it right.
        assert_eq!(made(json!({"type": "lerp", "alpha": 0.5, "first": -1.0, "second": 1.0}), "max")["type"], "max");
    }

    #[test]
    fn the_largest_number_of_a_noise() {
        let noise = json!({"type": "noise", "noise": "a:noise", "xz_scale": 1.0, "y_scale": 1.0});
        let mix = json!({"type": "lithostitched:mix", "input": 0.5, "argument1": noise, "argument2": 9.0});
        let from = made(mix, "max")["min_inclusive"].as_f64().unwrap();
        // One octave: 4 times 1/6 through 0.2.
        assert!((from - 10.0 / 3.0).abs() < 1e-5, "{from}");
    }
}
