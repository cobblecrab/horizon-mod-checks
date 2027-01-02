//! Where a feature may stand: conditions, and the steps that move a place or multiply it.
use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::features::ints;
use crate::json::{Read, array, field, float, float_or, id, int, int_or, int_range, ours, text};
use crate::land::{At, Dice, Ints, Land, Maker, Plan, Predicate, Top, moved};
use crate::predicates::{place, predicate};

/// The parts of the noise router that a condition or a modifier can name.
pub const ROUTER: [&str; 15] = [
    "barrier",
    "fluid_level_floodedness",
    "fluid_level_spread",
    "lava",
    "temperature",
    "vegetation",
    "continents",
    "erosion",
    "depth",
    "ridges",
    "preliminary_surface_level",
    "final_density",
    "vein_toggle",
    "vein_ridged",
    "vein_gap",
];

pub enum Condition {
    AllOf(Vec<Condition>),
    AnyOf(Vec<Condition>),
    Not(Box<Condition>),
    MultipleOf(Vec<Condition>, (i32, i32)),
    Grid { radius: i32, step: i32, condition: Box<Condition>, allowed: (i32, i32) },
    Height { top: Option<Top>, relative: bool, allowed: (i32, i32) },
    InBiome(Arc<BTreeSet<String>>),
    Offset(Box<Condition>, At),
    Density(Value, (f64, f64)),
    Router(String, (f64, f64)),
    True,
}

impl Condition {
    /// A list stands for all of it.
    pub fn read(maker: &dyn Maker, value: &Value) -> Read<Self> {
        if let Value::Array(list) = value {
            return Ok(Self::AllOf(list.iter().map(|one| Self::read(maker, one)).collect::<Read<_>>()?));
        }
        let name = text(value, "type")?;
        let list = || array(value, "conditions")?.iter().map(|one| Self::read(maker, one)).collect::<Read<Vec<_>>>();
        let inner = || Self::read(maker, field(value, "condition")?).map(Box::new);
        let values = || Ok::<_, String>((float_or(value, "min_inclusive", f64::MIN)?, float_or(value, "max_inclusive", f64::MAX)?));
        let positive = |key: &str| match int(field(value, key)?)? {
            number if number > 0 => Ok(number),
            number => Err(format!("{key}: Value must be positive: {number}")),
        };
        Ok(match ours(name) {
            Some("all_of") => Self::AllOf(list()?),
            Some("any_of") => Self::AnyOf(list()?),
            Some("not") => Self::Not(inner()?),
            Some("multiple_of") => Self::MultipleOf(list()?, int_range(field(value, "allowed_count")?)?),
            Some("grid") => Self::Grid {
                radius: positive("radius")?,
                step: positive("distance_between_points")?,
                condition: inner()?,
                allowed: int_range(field(value, "allowed_count")?)?,
            },
            Some("height_filter") => {
                let top = value.get("heightmap").and_then(Value::as_str).map(Top::read).transpose()?;
                let relative = match text(value, "range_type")? {
                    "absolute" => false,
                    "heightmap_relative" => true,
                    other => return Err(format!("Unknown range type {other}")),
                };
                if relative && top.is_none() {
                    return Err("Heightmap relative range type must be used with a heightmap".into());
                }
                Self::Height { top, relative, allowed: int_range(field(value, "permitted_range")?)? }
            }
            Some("in_biome") => Self::InBiome(maker.biomes(field(value, "biomes")?)?),
            Some("offset") => Self::Offset(inner()?, place(field(value, "offset")?)?),
            Some("sample_density") => Self::Density(field(value, "density_function")?.clone(), values()?),
            Some("sample_noise_router") => {
                let target = text(value, "target")?;
                if !ROUTER.contains(&target) {
                    return Err(format!("Unknown noise router target {target}"));
                }
                Self::Router(target.to_owned(), values()?)
            }
            Some("true") => Self::True,
            _ => return Err(format!("Unknown placement condition {name}")),
        })
    }

    pub fn test(&self, plan: &mut dyn Plan, at: At) -> bool {
        match self {
            Self::AllOf(list) => list.iter().all(|one| one.test(plan, at)),
            Self::AnyOf(list) => list.iter().any(|one| one.test(plan, at)),
            Self::Not(one) => !one.test(plan, at),
            Self::MultipleOf(list, allowed) => {
                let mut count = 0;
                for one in list {
                    if one.test(plan, at) {
                        count += 1;
                        if allowed.1 < count {
                            return false;
                        }
                    }
                }
                (allowed.0..=allowed.1).contains(&count)
            }
            Self::Grid { radius, step, condition, allowed } => {
                let mut count = 0;
                for x in (at[0] - radius..=at[0] + radius).step_by(*step as usize) {
                    for z in (at[2] - radius..=at[2] + radius).step_by(*step as usize) {
                        if condition.test(plan, [x, at[1], z]) {
                            count += 1;
                            if allowed.1 < count {
                                return false;
                            }
                        }
                    }
                }
                (allowed.0..=allowed.1).contains(&count)
            }
            Self::Height { top, relative, allowed } => {
                let y = match top {
                    None => at[1],
                    Some(top) => {
                        let ground = plan.first_free(*top, at[0], at[2]);
                        if *relative { at[1] - ground } else { ground }
                    }
                };
                (allowed.0..=allowed.1).contains(&y)
            }
            Self::InBiome(biomes) => biomes.contains(&plan.biome(at)),
            Self::Offset(one, by) => one.test(plan, moved(at, *by)),
            Self::Density(density, allowed) => {
                // Java says no on any other land, also when the function could be asked there.
                plan.noisy() && plan.density(density, at).is_some_and(|value| (allowed.0..=allowed.1).contains(&value))
            }
            Self::Router(target, allowed) => {
                plan.router(target, at).is_some_and(|value| (allowed.0..=allowed.1).contains(&value))
            }
            Self::True => true,
        }
    }
}

/// One of our steps in the list of a placed feature.
pub enum Step {
    Condition(Condition),
    /// As many as the noise says: the noise as a density function, what it's multiplied by, and what's added.
    NoiseSlope(Value, i32, i32),
    Offset([Arc<dyn Ints>; 3]),
    /// The game's own filter, for a predicate that holds one of ours.
    Predicate(Arc<dyn Predicate>),
    /// The game's own search up or down, for the same reason: what it looks for, where it may go on, and how far.
    Scan { target: Arc<dyn Predicate>, allowed: Option<Arc<dyn Predicate>>, up: bool, most: i32 },
}

pub fn step(maker: &dyn Maker, value: &Value) -> Read<Step> {
    let name = text(value, "type")?;
    Ok(match ours(name) {
        Some("condition") => Step::Condition(Condition::read(maker, field(value, "condition")?)?),
        Some("noise_slope") => Step::NoiseSlope(
            json!({
                "type": "minecraft:noise",
                "noise": id(value, "noise")?,
                "xz_scale": float(field(value, "xz_scale")?)?,
                "y_scale": float(field(value, "y_scale")?)?,
            }),
            int(field(value, "slope")?)?,
            int_or(value, "offset", 0)?,
        ),
        Some("offset") => {
            let side = |key: &str, most: i32| ints(maker, value, key, Some(json!(0)), -most, most);
            Step::Offset([side("x_offset", 16)?, side("y_offset", 4064)?, side("z_offset", 16)?])
        }
        Some("internal/predicate") => Step::Predicate(predicate(maker, field(value, "predicate")?)?),
        Some("internal/scan") => Step::Scan {
            target: predicate(maker, field(value, "target_condition")?)?,
            allowed: value.get("allowed_search_condition").map(|allowed| predicate(maker, allowed)).transpose()?,
            up: match text(value, "direction_of_search")? {
                "up" => true,
                "down" => false,
                other => return Err(format!("Can't search {other}")),
            },
            most: match int(field(value, "max_steps")?)? {
                most @ 1..=32 => most,
                most => return Err(format!("max_steps: {most} outside of range [1:32]")),
            },
        },
        _ => return Err(format!("Unknown placement modifier {name}")),
    })
}

/// The land there is and the plan of what comes, for a step in the list of a placed feature.
pub trait Ground: Land {
    fn plan(&mut self) -> &mut dyn Plan;
    fn land(&mut self) -> &mut dyn Land;
}

impl Step {
    pub fn places(&self, ground: &mut dyn Ground, dice: &mut dyn Dice, at: At) -> Vec<At> {
        let keep = |yes: bool| if yes { vec![at] } else { Vec::new() };
        match self {
            Self::Condition(condition) => keep(condition.test(ground.plan(), at)),
            Self::Predicate(predicate) => keep(predicate.test(ground.land(), at)),
            Self::Scan { target, allowed, up, most } => {
                let land = ground.land();
                let mut at = at;
                let goes_on = |land: &mut dyn Land, at: At| allowed.as_ref().is_none_or(|allowed| allowed.test(land, at));
                if !goes_on(land, at) {
                    return Vec::new();
                }
                for _ in 0..*most {
                    if target.test(land, at) {
                        return vec![at];
                    }
                    at[1] += if *up { 1 } else { -1 };
                    if at[1] < land.bottom() || at[1] > land.top() {
                        return Vec::new();
                    }
                    if !goes_on(land, at) {
                        break;
                    }
                }
                if target.test(land, at) { vec![at] } else { Vec::new() }
            }
            Self::NoiseSlope(noise, slope, offset) => {
                let value = ground.plan().density(noise, at).unwrap_or(0.0);
                let count = (value * f64::from(*slope)).ceil() as i32 + offset;
                vec![at; count.max(0) as usize]
            }
            Self::Offset(sides) => vec![std::array::from_fn(|axis| at[axis] + sides[axis].sample(dice))],
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::land::tests::{Field, Simple};
    use crate::land::{Blocks, Side};
    use crate::random::Legacy;

    /// Biomes and heights by a rule, a density that is the height, and a noise that is x.
    /// `false` for land that isn't made of noise.
    pub struct Rules(pub bool);
    impl Plan for Rules {
        fn biome(&mut self, at: At) -> String {
            if at[0] < 0 { "a:cold" } else { "a:hot" }.into()
        }
        fn first_free(&mut self, _: Top, x: i32, _: i32) -> i32 {
            x
        }
        fn noisy(&self) -> bool {
            self.0
        }
        fn density(&mut self, density: &Value, at: At) -> Option<f64> {
            if density["noise"] == "a:n" {
                return Some(f64::from(at[0]) * density["xz_scale"].as_f64()?);
            }
            (density == "a:height").then_some(f64::from(at[1]))
        }
        fn router(&mut self, target: &str, at: At) -> Option<f64> {
            (target == "erosion").then_some(f64::from(at[2]))
        }
    }

    pub struct Both(pub Field, pub Rules);
    impl Land for Both {
        fn blocks(&self) -> &dyn Blocks {
            self.0.blocks()
        }
        fn state(&mut self, at: At) -> u32 {
            self.0.state(at)
        }
        fn set(&mut self, at: At, state: u32) -> bool {
            self.0.set(at, state)
        }
        fn can_write(&mut self, at: At) -> bool {
            self.0.can_write(at)
        }
        fn biome(&mut self, at: At) -> String {
            Land::biome(&mut self.0, at)
        }
        fn height(&mut self, top: Top, x: i32, z: i32) -> i32 {
            self.0.height(top, x, z)
        }
        fn seed(&mut self) -> i64 {
            self.0.seed()
        }
        fn bottom(&mut self) -> i32 {
            self.0.bottom()
        }
        fn top(&mut self) -> i32 {
            self.0.top()
        }
        fn holds(&mut self, at: At, side: Side) -> bool {
            self.0.holds(at, side)
        }
        fn loot(&mut self, at: At, table: &str, seed: i64) -> bool {
            self.0.loot(at, table, seed)
        }
        fn spawner(&mut self, at: At, creature: &str) -> bool {
            self.0.spawner(at, creature)
        }
        fn structure_in(&mut self, structure: Option<&str>, low: At, high: At) -> bool {
            self.0.structure_in(structure, low, high)
        }
    }
    impl Ground for Both {
        fn plan(&mut self) -> &mut dyn Plan {
            &mut self.1
        }
        fn land(&mut self) -> &mut dyn Land {
            &mut self.0
        }
    }

    fn test(value: Value, at: At) -> bool {
        Condition::read(&Simple, &value).unwrap().test(&mut Rules(true), at)
    }

    #[test]
    fn conditions() {
        let cold = json!({"type": "lithostitched:in_biome", "biomes": "a:cold"});
        assert!(test(cold.clone(), [-1, 0, 0]) && !test(cold.clone(), [1, 0, 0]));
        let moved = json!({"type": "lithostitched:offset", "offset": [-5, 0, 0], "condition": cold});
        assert!(test(moved.clone(), [4, 0, 0]) && !test(moved.clone(), [5, 0, 0]));
        assert!(!test(json!([moved, cold]), [4, 0, 0]));
        assert!(test(json!({"type": "lithostitched:any_of", "conditions": [moved, cold]}), [4, 0, 0]));
        assert!(test(json!({"type": "lithostitched:not", "condition": cold}), [4, 0, 0]));
        assert!(test(json!({"type": "lithostitched:multiple_of", "allowed_count": 1, "conditions": [moved, cold]}), [4, 0, 0]));
        let grid = |count: i32| json!({"type": "lithostitched:grid", "radius": 2, "distance_between_points": 2, "condition": cold, "allowed_count": count});
        assert!(test(grid(3), [0, 0, 0]) && !test(grid(2), [0, 0, 0]));
        let density = json!({"type": "lithostitched:sample_density", "density_function": "a:height", "min_inclusive": 3});
        assert!(test(density.clone(), [0, 3, 0]) && !test(density, [0, 2, 0]));
        // On land that isn't made of noise the answer is always no.
        let any = json!({"type": "lithostitched:sample_density", "density_function": "a:height"});
        assert!(test(any.clone(), [0, 3, 0]) && !Condition::read(&Simple, &any).unwrap().test(&mut Rules(false), [0, 3, 0]));
        assert!(!test(json!({"type": "lithostitched:sample_noise_router", "target": "depth"}), [0, 0, 0]));
        assert!(test(json!({"type": "lithostitched:sample_noise_router", "target": "erosion", "max_inclusive": -1}), [0, 0, -1]));
        let height = |kind: &str| json!({"type": "lithostitched:height_filter", "range_type": kind, "heightmap": "OCEAN_FLOOR_WG", "permitted_range": [1, 5]});
        assert!(test(height("absolute"), [5, 90, 0]) && !test(height("absolute"), [6, 3, 0]));
        assert!(test(height("heightmap_relative"), [80, 85, 0]));
        assert!(Condition::read(&Simple, &json!({"type": "lithostitched:height_filter", "range_type": "heightmap_relative", "permitted_range": 1})).is_err());
    }

    #[test]
    fn steps() {
        let mut ground = Both(Field::new("stone"), Rules(true));
        let mut dice = Legacy::new(2);
        let mut places = |value: Value, at: At| step(&Simple, &value).unwrap().places(&mut ground, &mut dice, at);
        let slope = json!({"type": "lithostitched:noise_slope", "noise": "a:n", "slope": 2, "offset": -1, "xz_scale": 0.3, "y_scale": 0});
        assert_eq!(places(slope.clone(), [5, 0, 0]), [[5, 0, 0]; 2]);
        assert!(places(slope, [-5, 0, 0]).is_empty());
        assert_eq!(places(json!({"type": "lithostitched:offset", "y_offset": -20}), [5, 0, 0]), [[5, -20, 0]]);
        let filter = json!({"type": "lithostitched:internal/predicate", "predicate": {"type": "lithostitched:matching_biomes", "biomes": "a:cold"}});
        assert_eq!(places(filter, [5, 0, 0]).len(), 0);
        assert!(step(&Simple, &json!({"type": "lithostitched:offset", "x_offset": 17})).is_err());
    }
}
