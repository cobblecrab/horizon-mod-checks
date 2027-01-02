//! The game's own features, pickers and questions with one of ours in them that the game has no words for, such as a chance in
//! what a disk replaces. The game asks a tag about a block, or draws a number, and gets our answer.
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::json::{Read, full, ours};
use crate::land::{At, Dice, Land, Maker, Predicate, Provider};
use crate::predicates::{predicate, provider};

/// The kinds of ours that can stay in one of the game's own pieces.
const QUESTIONS: [&str; 7] = ["block_state", "grid", "in_structure", "matching_biomes", "multiple_of", "offset", "random_chance"];
const PICKERS: [&str; 2] = ["random_block", "weighted"];

/// No block has this tag. The game asks our land about it.
const TAG: &str = "lithostitched:internal/asked/";
/// The totals of the lists that stand for our pickers. The game itself never draws a number that large.
const TOTAL: i32 = 1 << 30;

fn kind(value: &Value) -> Option<&str> {
    value.get("type").and_then(Value::as_str).and_then(ours)
}

pub fn is_question(name: &str) -> bool {
    QUESTIONS.contains(&name)
}

/// Whether this one reads what is in it by itself: a step of ours, which can have the name of a question, or a feature.
fn by_itself(key: &str, value: &Value) -> bool {
    match (key, kind(value)) {
        (_, None) | ("foliage_placer" | "root_placer" | "trunk_placer", _) => false,
        ("placement", _) => true,
        (_, Some(name)) => !QUESTIONS.contains(&name) && !PICKERS.contains(&name),
    }
}

/// Whether one of ours is still in there, but for what is in a feature or a step of ours.
pub fn left(value: &Value) -> bool {
    left_in("", value)
}

fn left_in(key: &str, value: &Value) -> bool {
    match value {
        _ if by_itself(key, value) => false,
        Value::Array(list) => list.iter().any(|one| left_in(key, one)),
        Value::Object(fields) => match kind(value) {
            Some(name) if QUESTIONS.contains(&name) || PICKERS.contains(&name) => true,
            _ => fields.iter().any(|(key, inner)| left_in(key, inner)),
        },
        _ => false,
    }
}

struct Pick {
    provider: Arc<dyn Provider>,
    /// The number in the game's list that gives each block.
    numbers: HashMap<u32, i32>,
}

/// What of ours is in a piece of the game's.
#[derive(Default)]
pub struct Asked {
    questions: Vec<Arc<dyn Predicate>>,
    picks: Vec<Pick>,
}

impl Asked {
    /// The piece as the game can read it, and what it asks us then. `None` where the game can read it as it is.
    pub fn read(maker: &dyn Maker, value: &Value) -> Read<Option<(Value, Self)>> {
        if !left(value) {
            return Ok(None);
        }
        let mut asked = Self::default();
        let new = asked.replaced(maker, "", value)?;
        Ok(Some((new, asked)))
    }

    fn replaced(&mut self, maker: &dyn Maker, key: &str, value: &Value) -> Read<Value> {
        if by_itself(key, value) {
            return Ok(value.clone());
        }
        Ok(match (value, kind(value)) {
            (Value::Array(list), _) => Value::Array(list.iter().map(|one| self.replaced(maker, key, one)).collect::<Read<_>>()?),
            (_, Some(name)) if QUESTIONS.contains(&name) => {
                self.questions.push(predicate(maker, value)?);
                json!({"type": "minecraft:matching_block_tag", "tag": format!("{TAG}question/{}", self.questions.len() - 1)})
            }
            (_, Some(name)) if PICKERS.contains(&name) => self.picker(maker, value)?,
            (Value::Object(fields), _) => {
                let mut new = Map::new();
                for (key, inner) in fields {
                    new.insert(key.clone(), self.replaced(maker, key, inner)?);
                }
                Value::Object(new)
            }
            _ => value.clone(),
        })
    }

    /// A question tells us the place, and says yes. Then the game draws from a list with every block that can come out, and we
    /// tell it which.
    fn picker(&mut self, maker: &dyn Maker, value: &Value) -> Read<Value> {
        let number = self.picks.len() as i32;
        let provider = provider(maker, value)?;
        let mut names = BTreeSet::from(["minecraft:air".to_owned()]);
        named(maker, value, &mut names);
        let states: Vec<(u32, Value)> = names.iter().flat_map(|name| maker.states(name)).collect();
        let first = TOTAL + number - (states.len() as i32 - 1);
        let mut numbers = HashMap::new();
        let mut entries = Vec::new();
        for (place, (state, data)) in states.into_iter().enumerate() {
            numbers.insert(state, if place == 0 { 0 } else { first + place as i32 - 1 });
            entries.push(json!({"data": data, "weight": if place == 0 { first } else { 1 }}));
        }
        self.picks.push(Pick { provider, numbers });
        Ok(json!({
            "type": "minecraft:rule_based",
            "rules": [{
                "if_true": {"type": "minecraft:matching_block_tag", "tag": format!("{TAG}pick/{number}")},
                "then": {"type": "minecraft:weighted", "entries": entries},
            }],
        }))
    }
}

/// Every block that a picker names. More than can come out is no harm.
fn named(maker: &dyn Maker, value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::String(name) if name.starts_with('#') => names.extend(maker.blocks(value).iter().flat_map(|list| list.iter().cloned())),
        Value::String(name) if maker.is_block(&full(name)) => {
            names.insert(full(name));
        }
        Value::Array(list) => list.iter().for_each(|one| named(maker, one, names)),
        Value::Object(fields) => fields.iter().filter(|(key, _)| *key != "type").for_each(|(_, one)| named(maker, one, names)),
        _ => {}
    }
}

/// Our answers while one piece of the game's runs.
pub struct Answers<'a, 'b> {
    asked: &'a Asked,
    dice: RefCell<&'a mut (dyn Dice + 'b)>,
    /// The number of the block that was picked last.
    picked: Cell<i32>,
}

impl<'a, 'b> Answers<'a, 'b> {
    pub fn new(asked: &'a Asked, dice: &'a mut (dyn Dice + 'b)) -> Self {
        Self { asked, dice: RefCell::new(dice), picked: Cell::new(0) }
    }

}

pub trait AnswersTags {
    /// What the game gets to hear when it asks for this tag. `None` for a tag that isn't one of these.
    fn tag(&self, name: &str, land: &mut dyn Land, at: At) -> Option<bool>;
}

impl AnswersTags for Answers<'_, '_> {
    fn tag(&self, name: &str, land: &mut dyn Land, at: At) -> Option<bool> {
        let (what, number) = name.strip_prefix(TAG)?.split_once('/')?;
        let number: usize = number.parse().ok()?;
        if what == "question" {
            return self.asked.questions.get(number).map(|question| question.test(land, at));
        }
        let pick = self.asked.picks.get(number)?;
        let state = pick.provider.state(land, &mut **self.dice.borrow_mut(), at);
        // A block that the picker doesn't name can only be the one that is there already: then nothing is picked.
        let number = pick.numbers.get(&state);
        self.picked.set(number.copied().unwrap_or(0));
        Some(number.is_some())
    }
}

/// The numbers for the game, with ours for the lists that stand for a picker.
pub struct Told<'a, 'b, 'c>(pub &'c Answers<'a, 'b>);

impl Dice for Told<'_, '_, '_> {
    fn below(&mut self, bound: i32) -> i32 {
        if (TOTAL..TOTAL + self.0.asked.picks.len() as i32).contains(&bound) {
            return self.0.picked.get();
        }
        self.0.dice.borrow_mut().below(bound)
    }
    fn float(&mut self) -> f32 {
        self.0.dice.borrow_mut().float()
    }
    fn double(&mut self) -> f64 {
        self.0.dice.borrow_mut().double()
    }
    fn long(&mut self) -> i64 {
        self.0.dice.borrow_mut().long()
    }
    fn int(&mut self) -> i32 {
        self.0.dice.borrow_mut().int()
    }
    fn boolean(&mut self) -> bool {
        self.0.dice.borrow_mut().boolean()
    }
    fn gaussian(&mut self) -> f64 {
        self.0.dice.borrow_mut().gaussian()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::tests::{Field, Simple};
    use crate::random::Legacy;

    /// Goes through a picker as the game does.
    fn pick(value: &Value, answers: &Answers, land: &mut Field, at: At) -> Value {
        let rule = &value["rules"][0];
        assert_eq!(answers.tag(rule["if_true"]["tag"].as_str().unwrap(), land, at), Some(true));
        let entries = rule["then"]["entries"].as_array().unwrap();
        let mut left = Told(answers).below(entries.iter().map(|entry| entry["weight"].as_i64().unwrap() as i32).sum());
        let found = entries.iter().find(|entry| {
            left -= entry["weight"].as_i64().unwrap() as i32;
            left < 0
        });
        found.unwrap()["data"]["id"].clone()
    }

    #[test]
    fn the_game_gets_our_answers() {
        let picker = |one: &str, other: &str| {
            json!({"type": "lithostitched:weighted", "entries": [{"data": {"block": one}, "weight": 3}, {"data": {"block": other}, "weight": 2}]})
        };
        let feature = json!({
            "type": "minecraft:disk",
            "state_provider": picker("stone", "chest"),
            "other": picker("water", "stone"),
            "target": {"type": "minecraft:not", "predicate": {"type": "lithostitched:offset", "offset": [0, 1, 0], "predicate": {"type": "a:is", "blocks": "stone"}}},
            "placement": [{"type": "lithostitched:offset", "x_offset": 3}],
        });
        let (new, asked) = Asked::read(&Simple, &feature).unwrap().unwrap();
        assert!(!left(&new) && Asked::read(&Simple, &new).unwrap().is_none());
        assert_eq!(new["placement"], feature["placement"]);
        let mut land = Field::new("minecraft:stone");
        let (mut dice, mut same) = (Legacy::new(7), Legacy::new(7));
        let answers = Answers::new(&asked, &mut dice);
        for _ in 0..50 {
            for (key, names) in [("state_provider", ["minecraft:stone", "minecraft:chest"]), ("other", ["minecraft:water", "minecraft:stone"])] {
                let right = names[usize::from(same.below(5) >= 3)];
                assert_eq!(pick(&new[key], &answers, &mut land, [0; 3]), right);
            }
            assert_eq!(Told(&answers).below(16), same.below(16));
        }
        let tag = new["target"]["predicate"]["tag"].as_str().unwrap();
        let ask = |land: &mut Field, y: i32| answers.tag(tag, land, [0, y, 0]).unwrap();
        assert_ne!(ask(&mut land, 0), ask(&mut land, 200));
        assert_eq!(answers.tag("minecraft:logs", &mut land, [0; 3]), None);
    }
}
