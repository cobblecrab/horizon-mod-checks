//! A list inside a list. The game's own list only holds blocks, so `compile.rs` writes one long list with the same odds. The
//! original takes a number for each list it goes through though, and every number after it depends on that. So this goes
//! through the lists as the original does, and answers the game with the number that gives the same block in the long list.
use serde_json::Value;

use crate::json::Read;
use crate::land::Dice;

/// Beside the entries of a long list: how the original draws from it.
pub const KEY: &str = "lithostitched:draws";

/// No feature of the game asks for a number this large, so one of these always belongs to a list.
const SMALLEST: i64 = 1 << 20;

/// By how much to make all weights larger, so that a list can be told from any other question by its total alone.
pub fn times(weights: impl Iterator<Item = i32>, draws: &Value) -> Read<i32> {
    let total: i64 = weights.map(i64::from).sum();
    let own = draws.to_string().bytes().fold(7u32, |sum, letter| sum.wrapping_mul(31).wrapping_add(letter.into())) % 211;
    let times = (SMALLEST / total + 1 + i64::from(own)).min(i64::from(i32::MAX) / total);
    if times * total < SMALLEST { Err("The weights in a weighted list are too large".into()) } else { Ok(times as i32) }
}

/// Whether there is a long list in this feature itself, not in another one of ours in it.
pub fn inside(value: &Value) -> bool {
    match value {
        Value::Array(list) => list.iter().any(inside),
        Value::Object(fields) => {
            let ours = fields.get("type").and_then(Value::as_str).is_some_and(|kind| kind.starts_with("lithostitched:"));
            !ours && (fields.contains_key(KEY) || fields.values().any(inside))
        }
        _ => false,
    }
}

#[derive(Debug, PartialEq)]
enum Draw {
    One,
    Among(i32),
    List(Vec<(i32, Draw)>),
}

impl Draw {
    fn read(value: &Value) -> Option<Self> {
        Some(match value {
            Value::Null => Self::One,
            Value::Number(count) => Self::Among(count.as_i64()? as i32),
            _ => {
                let weights = value["weights"].as_array()?.iter().map(|weight| weight.as_i64().map(|weight| weight as i32));
                let inside = value["inside"].as_array()?.iter().map(Self::read);
                Self::List(weights.zip(inside).map(|(weight, draw)| Some((weight?, draw?))).collect::<Option<_>>()?)
            }
        })
    }

    fn size(&self) -> usize {
        match self {
            Self::One => 1,
            Self::Among(count) => *count as usize,
            Self::List(list) => list.iter().map(|(_, draw)| draw.size()).sum(),
        }
    }

    /// Which one of the long list.
    fn draw(&self, dice: &mut dyn Dice) -> usize {
        match self {
            Self::One => 0,
            Self::Among(count) => dice.below(*count) as usize,
            Self::List(list) => {
                let mut left = dice.below(list.iter().map(|(weight, _)| weight).sum());
                let mut before = 0;
                for (weight, draw) in list {
                    if left < *weight {
                        return before + draw.draw(dice);
                    }
                    left -= weight;
                    before += draw.size();
                }
                0
            }
        }
    }
}

#[derive(Debug, PartialEq)]
struct Long {
    total: i32,
    /// The first number of each entry.
    starts: Vec<i32>,
    draw: Draw,
}

/// The long lists in a feature.
#[derive(Debug, Default)]
pub struct Lists(Vec<Long>);

impl Lists {
    pub fn read(feature: &Value) -> Read<Self> {
        let mut found = Self::default();
        found.collect(feature)?;
        Ok(found)
    }

    fn collect(&mut self, value: &Value) -> Read<()> {
        match value {
            Value::Array(list) => list.iter().try_for_each(|one| self.collect(one)),
            Value::Object(fields) => {
                if let Some(draws) = fields.get(KEY) {
                    let mut total = 0;
                    let mut starts = Vec::new();
                    for (_, weight) in crate::json::weighted(crate::json::field(value, "entries")?)? {
                        starts.push(total);
                        total += weight;
                    }
                    let draw = Draw::read(draws).filter(|draw| draw.size() == starts.len()).ok_or("A list that doesn't fit its draws")?;
                    let new = Long { total, starts, draw };
                    match self.0.iter().find(|long| long.total == total) {
                        Some(same) if *same == new => {}
                        Some(_) => return Err("Two different lists with the same total".into()),
                        None => self.0.push(new),
                    }
                }
                fields.values().try_for_each(|one| self.collect(one))
            }
            _ => Ok(()),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The numbers of a world, with the original's draws for long lists.
pub struct Through<'a>(pub &'a mut dyn Dice, pub &'a Lists);

impl Dice for Through<'_> {
    fn below(&mut self, bound: i32) -> i32 {
        match self.1.0.iter().find(|long| long.total == bound) {
            Some(long) => long.starts[long.draw.draw(self.0)],
            None => self.0.below(bound),
        }
    }
    fn float(&mut self) -> f32 {
        self.0.float()
    }
    fn double(&mut self) -> f64 {
        self.0.double()
    }
    fn long(&mut self) -> i64 {
        self.0.long()
    }
    fn int(&mut self) -> i32 {
        self.0.int()
    }
    fn boolean(&mut self) -> bool {
        self.0.boolean()
    }
    fn gaussian(&mut self) -> f64 {
        self.0.gaussian()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Gives these numbers, and remembers what was asked.
    struct Told(Vec<i32>, Vec<i32>);
    impl Dice for Told {
        fn below(&mut self, bound: i32) -> i32 {
            self.1.push(bound);
            self.0.remove(0)
        }
        fn float(&mut self) -> f32 {
            0.0
        }
        fn double(&mut self) -> f64 {
            0.0
        }
        fn long(&mut self) -> i64 {
            0
        }
        fn int(&mut self) -> i32 {
            0
        }
        fn boolean(&mut self) -> bool {
            false
        }
        fn gaussian(&mut self) -> f64 {
            0.0
        }
    }

    #[test]
    fn a_long_list_is_drawn_from_as_the_original_does() {
        // 3 for one block, 4 for one of three.
        let draws = json!({"weights": [3, 4], "inside": [null, 3]});
        let weights = [9, 4, 4, 4];
        let times = times(weights.into_iter(), &draws).unwrap();
        let entries: Vec<Value> = weights.iter().map(|weight| json!({"data": {}, "weight": weight * times})).collect();
        let feature = json!({"type": "minecraft:simple_block", "to_place": {"type": "minecraft:weighted", "entries": entries, KEY: draws}});
        assert!(inside(&feature));
        assert!(!inside(&json!({"feature": {"type": "lithostitched:internal/theirs", "feature": feature}})));
        let lists = Lists::read(&feature).unwrap();
        let total = 21 * times;
        let mut told = Told(vec![2, 3, 2, 5], Vec::new());
        assert_eq!(Through(&mut told, &lists).below(total), 0);
        assert_eq!(Through(&mut told, &lists).below(total), 17 * times);
        assert_eq!(Through(&mut told, &lists).below(16), 5);
        assert_eq!(told.1, [7, 7, 3, 16]);
    }
}
