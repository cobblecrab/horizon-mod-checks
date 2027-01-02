//! What this mod can ask about a block, and the blocks it picks.
use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::Value;

use crate::json::{Read, array, field, float, full, id, int, int_range, ours, text, weighted};
use crate::land::{At, Dice, Land, Maker, Predicate, Provider, moved};
use crate::random::Legacy;

/// Reads a predicate: one of ours, one that holds others, or one of the game's own.
pub fn predicate(maker: &dyn Maker, value: &Value) -> Read<Arc<dyn Predicate>> {
    let name = text(value, "type")?;
    // The game's own that hold others: ours may be in there.
    let list = |key: &str| -> Read<Vec<Arc<dyn Predicate>>> {
        array(value, key)?.iter().map(|one| predicate(maker, one)).collect()
    };
    if ours(name).is_none() {
        if !holds_ours(value) {
            return maker.predicate(value);
        }
        return Ok(match full(name).as_str() {
            "minecraft:all_of" => Arc::new(All(list("predicates")?)),
            "minecraft:any_of" => Arc::new(Any(list("predicates")?)),
            "minecraft:not" => Arc::new(Not(predicate(maker, field(value, "predicate")?)?)),
            "minecraft:volume_match" => Arc::new(Volume {
                low: place(field(value, "min")?)?,
                high: place(field(value, "max")?)?,
                predicate: predicate(maker, field(value, "match")?)?,
            }),
            other => return Err(format!("{other} can't hold a predicate of Lithostitched")),
        });
    }
    Ok(match ours(name) {
        Some("block_state") => {
            let offset = value.get("offset").map_or(Ok([0; 3]), place)?;
            let mut properties = Vec::new();
            for (name, asked) in field(value, "properties")?.as_object().ok_or("properties: not a map")? {
                properties.push((name.clone(), Asked::read(asked)?));
            }
            Arc::new(State { offset, properties })
        }
        Some("grid") => Arc::new(Grid {
            radius: positive(value, "radius")?,
            step: positive(value, "distance_between_points")?,
            predicate: predicate(maker, field(value, "predicate")?)?,
            allowed: int_range(field(value, "allowed_count")?)?,
        }),
        Some("in_structure") => {
            let search = field(value, "search_range")?;
            let within = |number: i32, most: i32| {
                if (0..=most).contains(&number) { Ok(number) } else { Err(format!("search_range: {number} outside of range")) }
            };
            let (wide, high) = if search.is_object() {
                let wide = within(int(field(search, "horizontal")?)?, 32)?;
                (wide, search.get("vertical").map_or(Ok(4064), |high| within(int(high)?, 4064))?)
            } else {
                let range = within(int(search)?, 32)?;
                (range, range)
            };
            let structure = value.get("structure").map(|_| id(value, "structure")).transpose()?;
            Arc::new(InStructure { structure, wide, high })
        }
        Some("matching_biomes") => Arc::new(InBiome(maker.biomes(field(value, "biomes")?)?)),
        Some("multiple_of") => {
            Arc::new(MultipleOf { predicates: list("predicates")?, allowed: int_range(field(value, "allowed_count")?)? })
        }
        Some("offset") => Arc::new(Offset {
            predicate: predicate(maker, field(value, "predicate")?)?,
            offset: place(field(value, "offset")?)?,
        }),
        Some("random_chance") => Arc::new(Chance(chance(value)?)),
        _ => return Err(format!("Unknown block predicate {name}")),
    })
}

/// Whether something of ours is anywhere in there.
pub fn holds_ours(value: &Value) -> bool {
    match value {
        Value::Object(fields) => {
            fields.get("type").and_then(Value::as_str).and_then(ours).is_some() || fields.values().any(holds_ours)
        }
        Value::Array(list) => list.iter().any(holds_ours),
        _ => false,
    }
}

fn positive(value: &Value, key: &str) -> Read<i32> {
    let number = int(field(value, key)?)?;
    if number > 0 { Ok(number) } else { Err(format!("{key}: Value must be positive: {number}")) }
}

pub fn chance(value: &Value) -> Read<f32> {
    let chance = float(field(value, "chance")?)? as f32;
    if (0.0..=1.0).contains(&chance) { Ok(chance) } else { Err(format!("chance: {chance} outside of range [0.0:1.0]")) }
}

/// Three whole numbers.
pub fn place(value: &Value) -> Read<At> {
    let list = value.as_array().filter(|list| list.len() == 3).ok_or_else(|| format!("Not a place: {value}"))?;
    Ok([int(&list[0])?, int(&list[1])?, int(&list[2])?])
}

struct All(Vec<Arc<dyn Predicate>>);
impl Predicate for All {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        self.0.iter().all(|one| one.test(land, at))
    }
}

struct Any(Vec<Arc<dyn Predicate>>);
impl Predicate for Any {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        self.0.iter().any(|one| one.test(land, at))
    }
}

struct Not(Arc<dyn Predicate>);
impl Predicate for Not {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        !self.0.test(land, at)
    }
}

struct Volume {
    low: At,
    high: At,
    predicate: Arc<dyn Predicate>,
}
impl Predicate for Volume {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        let (low, high) = (moved(at, self.low), moved(at, self.high));
        (low[0]..=high[0]).all(|x| {
            (low[1]..=high[1]).all(|y| (low[2]..=high[2]).all(|z| self.predicate.test(land, [x, y, z])))
        })
    }
}

/// What a property has to be: one value, or from one to another.
pub enum Asked {
    Exactly(String),
    Between(Option<String>, Option<String>),
}

impl Asked {
    pub fn read(value: &Value) -> Read<Self> {
        let word = |value: &Value| match value {
            Value::String(word) => Ok(word.clone()),
            _ => Err(format!("Not a string: {value}")),
        };
        match value {
            Value::Object(sides) => Ok(Self::Between(
                sides.get("min").map(word).transpose()?,
                sides.get("max").map(word).transpose()?,
            )),
            other => word(other).map(Self::Exactly),
        }
    }

    pub fn fits(&self, there: &str) -> bool {
        // Numbers are compared as numbers. A name that isn't a value of the property never fits.
        let compare = |a: &str, b: &str| match (a.parse::<i32>(), b.parse::<i32>()) {
            (Ok(a), Ok(b)) => Some(a.cmp(&b)),
            _ => Some(order_of(a)?.cmp(&order_of(b)?)),
        };
        match self {
            Self::Exactly(value) => value == there,
            Self::Between(least, most) => {
                least.as_deref().is_none_or(|least| compare(there, least).is_some_and(std::cmp::Ordering::is_ge))
                    && most.as_deref().is_none_or(|most| compare(there, most).is_some_and(std::cmp::Ordering::is_le))
            }
        }
    }
}

/// Where a word stands among the values of its property. The words Java's own lists compare by their place in them.
fn order_of(word: &str) -> Option<usize> {
    const LISTS: [&[&str]; 9] = [
        &["false", "true"],
        &["down", "up", "north", "south", "west", "east"],
        &["x", "y", "z"],
        &["upper", "lower"],
        &["top", "bottom", "double"],
        &["straight", "inner_left", "inner_right", "outer_left", "outer_right"],
        &["none", "low", "tall"],
        &["single", "left", "right"],
        &["floor", "wall", "ceiling"],
    ];
    LISTS.iter().find_map(|list| list.iter().position(|other| *other == word))
}

struct State {
    offset: At,
    properties: Vec<(String, Asked)>,
}
impl Predicate for State {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        let state = land.state(moved(at, self.offset));
        let blocks = land.blocks();
        self.properties.iter().all(|(name, asked)| blocks.property(state, name).is_some_and(|there| asked.fits(there)))
    }
}

struct Grid {
    radius: i32,
    step: i32,
    predicate: Arc<dyn Predicate>,
    allowed: (i32, i32),
}
impl Predicate for Grid {
    fn test(&self, land: &mut dyn Land, [x, y, z]: At) -> bool {
        let mut count = 0;
        for x in (x - self.radius..=x + self.radius).step_by(self.step as usize) {
            for z in (z - self.radius..=z + self.radius).step_by(self.step as usize) {
                if self.predicate.test(land, [x, y, z]) {
                    count += 1;
                    if self.allowed.1 < count {
                        return false;
                    }
                }
            }
        }
        (self.allowed.0..=self.allowed.1).contains(&count)
    }
}

struct InStructure {
    structure: Option<String>,
    wide: i32,
    high: i32,
}
impl Predicate for InStructure {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        let low = moved(at, [-self.wide, -self.high, -self.wide]);
        land.structure_in(self.structure.as_deref(), low, moved(at, [self.wide, self.high, self.wide]))
    }
}

struct InBiome(Arc<BTreeSet<String>>);
impl Predicate for InBiome {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        self.0.contains(&land.biome(at))
    }
}

struct MultipleOf {
    predicates: Vec<Arc<dyn Predicate>>,
    allowed: (i32, i32),
}
impl Predicate for MultipleOf {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        let mut count = 0;
        for predicate in &self.predicates {
            if predicate.test(land, at) {
                count += 1;
                if self.allowed.1 < count {
                    return false;
                }
            }
        }
        (self.allowed.0..=self.allowed.1).contains(&count)
    }
}

struct Offset {
    predicate: Arc<dyn Predicate>,
    offset: At,
}
impl Predicate for Offset {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        self.predicate.test(land, moved(at, self.offset))
    }
}

struct Chance(f32);
impl Predicate for Chance {
    fn test(&self, land: &mut dyn Land, at: At) -> bool {
        Legacy::at_place(land.seed(), at).float() < self.0
    }
}

/// Reads what picks a block: ours, or the game's own.
pub fn provider(maker: &dyn Maker, value: &Value) -> Read<Arc<dyn Provider>> {
    match value.get("type").and_then(Value::as_str).and_then(ours) {
        None => maker.provider(value),
        Some("random_block") => Ok(Arc::new(RandomBlock(maker.blocks(field(value, "blocks")?)?))),
        Some("weighted") => {
            let mut entries = Vec::new();
            for (entry, weight) in weighted(field(value, "entries")?)? {
                entries.push((provider(maker, &entry)?, weight));
            }
            Ok(Arc::new(Weighted(entries)))
        }
        Some(other) => Err(format!("Unknown block state provider lithostitched:{other}")),
    }
}

struct RandomBlock(Arc<Vec<String>>);
impl Provider for RandomBlock {
    fn state(&self, land: &mut dyn Land, dice: &mut dyn Dice, _: At) -> u32 {
        if self.0.is_empty() {
            return land.blocks().usual("minecraft:air");
        }
        land.blocks().usual(&self.0[dice.below(self.0.len() as i32) as usize])
    }
}

struct Weighted(Vec<(Arc<dyn Provider>, i32)>);
impl Provider for Weighted {
    fn state(&self, land: &mut dyn Land, dice: &mut dyn Dice, at: At) -> u32 {
        match pick(&self.0, dice) {
            Some(provider) => provider.state(land, dice, at),
            None => land.blocks().usual("minecraft:air"),
        }
    }
}

/// `WeightedList.getRandom`: nothing, and no number drawn, when nothing has a weight.
pub fn pick<'a, T>(entries: &'a [(T, i32)], dice: &mut dyn Dice) -> Option<&'a T> {
    let all: i32 = entries.iter().map(|(_, weight)| weight).sum();
    if all <= 0 {
        return None;
    }
    let mut at = dice.below(all);
    entries.iter().find_map(|(entry, weight)| {
        at -= weight;
        (at < 0).then_some(entry)
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::land::tests::{Field, Simple};

    fn test(land: &mut Field, value: Value, at: At) -> bool {
        predicate(&Simple, &value).unwrap().test(land, at)
    }

    fn stone() -> Value {
        json!({"type": "minecraft:matching_blocks", "blocks": "stone"})
    }

    #[test]
    fn counting_blocks_around() {
        let mut land = Field::new("stone");
        let grid = |count: Value| json!({"type": "lithostitched:grid", "radius": 1, "distance_between_points": 1, "predicate": stone(), "allowed_count": count});
        assert!(test(&mut land, grid(json!(9)), [0, 10, 0]));
        land.place([1, 10, 1], "air");
        assert!(!test(&mut land, grid(json!(9)), [0, 10, 0]));
        assert!(test(&mut land, grid(json!({"min_inclusive": 8})), [0, 10, 0]));
        assert!(!test(&mut land, grid(json!({"max_inclusive": 7})), [0, 10, 0]));
        assert!(test(&mut land, grid(json!(0)), [0, 80, 0]));
        let some = json!({"type": "lithostitched:multiple_of", "allowed_count": [1, 1], "predicates": [stone(), {"type": "lithostitched:offset", "offset": [0, 60, 0], "predicate": stone()}]});
        assert!(test(&mut land, some.clone(), [0, 10, 0]));
        assert!(!test(&mut land, some, [0, 0, 0]));
    }

    #[test]
    fn states_places_and_chances() {
        let mut land = Field::new("stone");
        land.place([0, 70, 0], "chest");
        let facing = |facing: &str| json!({"type": "lithostitched:block_state", "offset": [0, -1, 0], "properties": {"facing": facing}});
        assert!(test(&mut land, facing("north"), [0, 71, 0]));
        assert!(!test(&mut land, facing("south"), [0, 71, 0]));
        // A block without the property never fits.
        assert!(!test(&mut land, facing("north"), [0, 61, 0]));
        assert!(test(&mut land, json!({"type": "lithostitched:matching_biomes", "biomes": ["a:cold"]}), [-1, 0, 0]));
        let near = |range: i32| json!({"type": "minecraft:not", "predicate": {"type": "lithostitched:in_structure", "search_range": range}});
        assert!(test(&mut land, near(4), [5, 0, 0]) && !test(&mut land, near(5), [5, 0, 0]));
        let chance = |chance: f32| json!({"type": "lithostitched:random_chance", "chance": chance});
        let hits = (0..1000).filter(|x| test(&mut land, chance(0.25), [*x, 0, 0])).count();
        assert!((200..300).contains(&hits), "{hits}");
        assert!(predicate(&Simple, &json!({"type": "lithostitched:in_structure", "search_range": 33})).is_err());
        assert!(predicate(&Simple, &chance(1.5)).is_err());
        assert!(Asked::Between(Some("2".into()), Some("10".into())).fits("9"));
        assert!(!Asked::Between(Some("2".into()), None).fits("1"));
    }

    #[test]
    fn picking_blocks() {
        let mut land = Field::new("stone");
        let weighted = json!({"type": "lithostitched:weighted", "entries": [{"data": {"block": "stone"}, "weight": 3}, {"type": "lithostitched:random_block", "blocks": ["dirt"]}]});
        let weighted = provider(&Simple, &weighted).unwrap();
        let mut dice = Legacy::new(1);
        let stones = (0..400).filter(|_| weighted.state(&mut land, &mut dice, [0; 3]) == 2).count();
        assert!((260..340).contains(&stones), "{stones}");
        let nothing = provider(&Simple, &json!({"type": "lithostitched:weighted", "entries": []})).unwrap();
        assert_eq!(nothing.state(&mut land, &mut dice, [0; 3]), 0);
    }
}
