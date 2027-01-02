//! Density functions the game has nothing for: worked out here, one place at a time.
use serde_json::Value;

use crate::fast_noise::FastNoise;
use crate::json::{Read, array, field, float, float_or, int, ours, range, text};
use crate::random::Legacy;

/// What the function under a number gives at a place.
pub type Inputs<'a> = dyn FnMut(usize, [i32; 3]) -> f64 + 'a;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    CellValue,
    Distance1,
    Distance2,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Debug)]
enum Kind {
    Axis(usize),
    /// Which only holds a place for another function, and is never worked out.
    Marker,
    Sin,
    Cos,
    Shift,
    Fast { noise: FastNoise, xz: f64, y: f64, shifts: [Option<usize>; 3] },
    /// The number of the layer at a height, moved up and down with a noise: `SurfaceSystem.getBand`.
    Layer(Vec<u8>),
    Cellular { size: [i32; 2], jitter: f32, answer: Answer, salt: i32, condition: Option<(f64, f64, f64)> },
}

#[derive(Clone, Debug)]
pub struct Leaf {
    kind: Kind,
    /// The functions it asks, as JSON.
    pub inputs: Vec<Value>,
    pub legacy: bool,
}

impl Leaf {
    pub fn read(value: &Value) -> Read<Self> {
        let name = text(value, "type")?;
        let mut inputs = Vec::new();
        let kind = match ours(name) {
            Some("axis") => Kind::Axis(match text(value, "axis")? {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                other => return Err(format!("Unknown axis {other}")),
            }),
            Some("wrapped_marker" | "original_marker") => Kind::Marker,
            Some(turn @ ("sin" | "cos")) => {
                inputs.push(value.get("input").or_else(|| value.get("argument")).ok_or("No key argument")?.clone());
                if turn == "sin" { Kind::Sin } else { Kind::Cos }
            }
            Some("shift") => {
                for key in ["input", "shift_x", "shift_y", "shift_z"] {
                    inputs.push(field(value, key)?.clone());
                }
                Kind::Shift
            }
            Some("fast_noise") => {
                let config = field(value, "config")?;
                // Only its name so far: `density::compile` fills in the rest before it's ever worked out.
                let noise = if config.is_string() {
                    FastNoise::read(&serde_json::json!({"type": "lithostitched:perlin", "frequency": 1}))?
                } else {
                    FastNoise::read(config)?
                };
                let mut shifts = [None; 3];
                for (place, key) in shifts.iter_mut().zip(["shift_x", "shift_y", "shift_z"]) {
                    if let Some(shift) = value.get(key)
                        && shift.as_f64() != Some(0.0)
                    {
                        *place = Some(inputs.len());
                        inputs.push(shift.clone());
                    }
                }
                Kind::Fast { noise, xz: float_or(value, "xz_scale", 1.0)?, y: float_or(value, "y_scale", 1.0)?, shifts }
            }
            Some("internal/layer") => {
                inputs.push(field(value, "noise")?.clone());
                let layers: Read<Vec<u8>> = array(value, "layers")?.iter().map(|layer| Ok(int(layer)? as u8)).collect();
                Kind::Layer(layers.ok().filter(|layers| !layers.is_empty()).ok_or("layers: not numbers")?)
            }
            Some("cellular") => {
                let size = field(value, "grid_dimensions")?;
                let size = match size {
                    Value::Object(both) => {
                        let vertical = both.get("vertical").and_then(|size| int(size).ok()).filter(|size| *size >= 0);
                        [int(field(size, "horizontal")?)?, vertical.unwrap_or(0)]
                    }
                    one => [int(one)?; 2],
                };
                if size[0] <= 0 {
                    return Err("grid_dimensions: must be positive".into());
                }
                let jitter = float(field(value, "jitter")?)? as f32;
                if !(0.0..=1.0).contains(&jitter) {
                    return Err(format!("jitter: {jitter} outside of range [0:1]"));
                }
                let condition = match value.get("condition") {
                    None => None,
                    Some(condition) => {
                        inputs.push(field(condition, "function")?.clone());
                        let (from, to) = range(field(condition, "range")?)?;
                        Some((from, to, float(field(condition, "fallback_value")?)?))
                    }
                };
                Kind::Cellular {
                    size,
                    jitter,
                    answer: match text(value, "return_type")? {
                        "cell_value" => Answer::CellValue,
                        "distance_1" => Answer::Distance1,
                        "distance_2" => Answer::Distance2,
                        "distance_2_add" => Answer::Add,
                        "distance_2_sub" => Answer::Sub,
                        "distance_2_mul" => Answer::Mul,
                        "distance_2_div" => Answer::Div,
                        other => return Err(format!("Unknown return type {other}")),
                    },
                    salt: int(field(value, "salt")?)?,
                    condition,
                }
            }
            _ => return Err(format!("Unknown density function {name}")),
        };
        Ok(Self { kind, inputs, legacy: value["legacy"].as_bool() == Some(true) })
    }

    /// What every value lies between. The game takes nothing above a million; the original's coordinates can be more.
    pub fn range(&self) -> [f32; 2] {
        match &self.kind {
            Kind::Axis(1) => [-4064.0, 4064.0],
            Kind::Marker => [0.0, 0.0],
            Kind::Layer(_) => [0.0, 255.0],
            Kind::Sin | Kind::Cos => [-1.0, 1.0],
            Kind::Fast { noise, .. } => [-noise.bound(), noise.bound()],
            _ => [-1e6, 1e6],
        }
    }

    /// Whether height can matter. The functions it asks may look at it.
    pub fn varies_with_y(&self) -> bool {
        match &self.kind {
            Kind::Axis(axis) => *axis == 1,
            Kind::Marker => false,
            Kind::Cellular { size, condition, .. } => size[1] != 0 || condition.is_some(),
            _ => true,
        }
    }

    /// Whether the function under this number is asked at the place itself, and not somewhere near it.
    pub fn asks_here(&self, input: usize) -> bool {
        match &self.kind {
            Kind::Shift => input != 0,
            Kind::Cellular { .. } => false,
            _ => true,
        }
    }

    pub fn at(&self, seed: i64, [x, y, z]: [i32; 3], inputs: &mut Inputs<'_>) -> f32 {
        let value = match &self.kind {
            Kind::Axis(axis) => f64::from([x, y, z][*axis]),
            Kind::Marker => 0.0,
            Kind::Sin => inputs(0, [x, y, z]).sin(),
            Kind::Cos => inputs(0, [x, y, z]).cos(),
            Kind::Layer(layers) => {
                // Rounded as `Math.round` does: exactly half goes up.
                let moved = (inputs(0, [x, y, z]) * 4.0 + 0.5).floor() as i32;
                f64::from(layers[(y + moved).rem_euclid(layers.len() as i32) as usize])
            }
            Kind::Shift => {
                let here = [x, y, z];
                let mut moved = here;
                for axis in 0..3 {
                    // Java cuts off what's behind the point, also below nought.
                    moved[axis] = (f64::from(here[axis]) + inputs(axis + 1, here)) as i32;
                }
                inputs(0, moved)
            }
            Kind::Fast { noise, xz, y: scale, shifts } => {
                let mut shift = |axis: usize| shifts[axis].map_or(0.0, |input| inputs(input, [x, y, z]));
                noise.sample(
                    seed,
                    f64::from(x) * xz + shift(0),
                    f64::from(y) * scale + shift(1),
                    f64::from(z) * xz + shift(2),
                )
            }
            Kind::Cellular { size, jitter, answer, salt, condition } => {
                cellular(seed, [x, y, z], *size, *jitter, *answer, *salt, *condition, inputs)
            }
        };
        let [least, most] = self.range();
        // The game takes small numbers and refuses one that isn't a number.
        if value.is_nan() { 0.0 } else { (value as f32).clamp(least, most) }
    }
}

#[allow(clippy::too_many_arguments)]
fn cellular(
    seed: i64,
    at: [i32; 3],
    size: [i32; 2],
    jitter: f32,
    answer: Answer,
    salt: i32,
    condition: Option<(f64, f64, f64)>,
    inputs: &mut Inputs<'_>,
) -> f64 {
    let flat = size[1] == 0;
    let grid = [at[0].div_euclid(size[0]), if flat { 0 } else { at[1].div_euclid(size[1]) }, at[2].div_euclid(size[0])];
    let (mut near, mut second) = (([0; 3], f32::MAX), ([0; 3], f32::MAX));
    let mut nearest_value = f32::MAX;
    let wide = (size[0] as f32 * jitter) as i32;
    let high = (size[1] as f32 * jitter) as i32;
    for xo in -1..=1 {
        for yo in if flat { 0..=0 } else { -1..=1 } {
            for zo in -1..=1 {
                let cell = [grid[0] + xo, grid[1] + yo, grid[2] + zo];
                let mut random = if flat {
                    Legacy::at_grid(seed, cell[0], cell[2], salt)
                } else {
                    Legacy::new(
                        i64::from(cell[0])
                            .wrapping_mul(341_873_128_712)
                            .wrapping_add(i64::from(cell[1]).wrapping_mul(297_845_856_431))
                            .wrapping_add(i64::from(cell[2]).wrapping_mul(132_897_987_541))
                            .wrapping_add(seed)
                            .wrapping_add(i64::from(salt)),
                    )
                };
                let x = cell[0].wrapping_mul(size[0]).wrapping_add(random.between(0, wide));
                let y = if flat { 0 } else { cell[1].wrapping_mul(size[1]).wrapping_add(random.between(0, high)) };
                let z = cell[2].wrapping_mul(size[0]).wrapping_add(random.between(0, wide));
                let value = random.float();
                let away = |to: i32, from: i32| f64::from(to.wrapping_sub(from));
                let (dx, dy, dz) = (away(x, at[0]), if flat { 0.0 } else { away(y, at[1]) }, away(z, at[2]));
                let distance = (dx * dx + dy * dy + dz * dz).sqrt() as f32;
                if distance < second.1 {
                    if distance < near.1 {
                        second = near;
                        near = ([x, y, z], distance);
                        nearest_value = value;
                    } else {
                        second = ([x, y, z], distance);
                    }
                }
            }
        }
    }
    let (one, two) = (near.1, second.1);
    let result = match answer {
        Answer::CellValue => f64::from(nearest_value),
        Answer::Distance1 => f64::from(one),
        Answer::Distance2 => f64::from(two),
        Answer::Add => f64::from(two + one) * 0.5,
        Answer::Sub => f64::from(two - one),
        Answer::Mul => f64::from(two * one) * 0.5,
        Answer::Div => f64::from(one / two),
    };
    let Some((from, to, fallback)) = condition else {
        return result;
    };
    let mut fails = |cell: [i32; 3]| !(from..=to).contains(&inputs(0, cell));
    if (answer != Answer::Distance2 && fails(near.0))
        || (!matches!(answer, Answer::Distance1 | Answer::CellValue) && fails(second.0))
    {
        return fallback;
    }
    result
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(value: Value, seed: i64, place: [i32; 3], inputs: &mut Inputs<'_>) -> f32 {
        Leaf::read(&value).unwrap().at(seed, place, inputs)
    }

    #[test]
    fn small_ones() {
        let mut half = |_: usize, _: [i32; 3]| 0.5;
        assert_eq!(at(json!({"type": "lithostitched:axis", "axis": "z"}), 0, [1, 2, -3], &mut half), -3.0);
        assert_eq!(at(json!({"type": "lithostitched:sin", "argument": 1}), 0, [0; 3], &mut half), 0.5f64.sin() as f32);
        assert_eq!(at(json!({"type": "lithostitched:cos", "argument": 1}), 0, [0; 3], &mut half), 0.5f64.cos() as f32);
    }

    #[test]
    fn a_shift_cuts_towards_nought() {
        let shift = json!({"type": "lithostitched:shift", "input": 0, "shift_x": 0, "shift_y": 0, "shift_z": 0});
        let mut inputs = |input: usize, place: [i32; 3]| match input {
            0 => f64::from(place[0] * 10_000 + place[1] * 100 + place[2]),
            _ => 0.75,
        };
        // 3.75 is 3, and -3.25 is -3.
        assert_eq!(at(shift, 0, [3, 4, -4], &mut inputs), 30_397.0);
    }

    /// `n` places, a seed and what the original's own class gives there: see `cellular_java`.
    #[test]
    fn cells_are_javas() {
        for (flat, answers) in [(true, JAVA_FLAT), (false, JAVA_HIGH)] {
            for (name, expected) in NAMES.iter().zip(answers) {
                let size = if flat { json!({"horizontal": 96}) } else { json!({"horizontal": 96, "vertical": 24}) };
                let cells = json!({"type": "lithostitched:cellular", "grid_dimensions": size, "jitter": 0.7, "return_type": name, "salt": 77});
                for (place, expected) in PLACES.into_iter().zip(expected) {
                    let ours = at(cells.clone(), -7_664_981_234_567_890_123, place, &mut |_, _| 0.0);
                    assert_eq!(ours, expected, "{name} at {place:?}, flat {flat}");
                }
            }
        }
    }

    #[test]
    fn a_cell_that_is_refused_gives_the_other_value() {
        let cells = |answer: &str, x: i32| {
            let value = json!({"type": "lithostitched:cellular", "grid_dimensions": 64, "jitter": 1, "return_type": answer, "salt": 1,
                "condition": {"function": "a:b", "range": {"min_inclusive": 0}, "fallback_value": -5}});
            at(value, 3, [x, 0, 0], &mut |_, place| f64::from(place[0]))
        };
        assert_eq!(cells("distance_1", -5000), -5.0);
        assert!(cells("distance_1", 5000) >= 0.0);
        assert_eq!(cells("distance_2_add", -5000), -5.0);
    }

    const NAMES: [&str; 7] = ["cell_value", "distance_1", "distance_2", "distance_2_add", "distance_2_sub", "distance_2_mul", "distance_2_div"];
    const PLACES: [[i32; 3]; 5] = [[0, 0, 0], [1234, -63, -987], [-40_000, 70, 30_111], [29_999_999, 319, -29_999_999], [-7, 12, 95]];
    const JAVA_FLAT: [[f32; 5]; 7] = [
        [0.53821015, 0.22431874, 0.18775463, 0.77631575, 0.7788579],
        [31.400637, 63.56886, 42.72002, 44.04543, 47.41308],
        [51.40039, 66.48308, 88.10221, 46.52956, 55.7853],
        [41.400513, 65.02597, 65.41112, 45.287495, 51.59919],
        [19.999754, 2.914219, 45.38219, 2.4841309, 8.372223],
        [807.0025, 2113.1267, 1881.8641, 1024.7073, 1322.4764],
        [0.61090267, 0.956166, 0.4848916, 0.94661176, 0.84992063],
    ];
    const JAVA_HIGH: [[f32; 5]; 7] = [
        [0.86301357, 0.14570892, 0.9695024, 0.7590553, 0.2646547],
        [26.551836, 30.88689, 27.477262, 42.178192, 48.09366],
        [50.48762, 35.02856, 36.510273, 45.585087, 54.34151],
        [38.51973, 32.957726, 31.993767, 43.881638, 51.217583],
        [23.935785, 4.14167, 9.0330105, 3.4068947, 6.2478523],
        [670.26953, 540.9617, 501.60117, 961.34827, 1306.7411],
        [0.5259078, 0.88176304, 0.7525899, 0.9252629, 0.88502616],
    ];
}
