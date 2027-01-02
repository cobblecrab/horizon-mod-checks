//! `MixRegistry`: brewing recipes in the data packs' `placebo/brewing_mixes`.
//!
//! What such a file says didn't change, but Minecraft's own potion recipes did: since 26.2 those are files in the data packs too. So
//! each mix becomes recipes of that kind, and [`rank`] keeps the order the original has: Minecraft's own first, and what changes the
//! bottle before what changes the potion.
use std::sync::{Mutex, PoisonError};

use mod_api::serde_json::{Value, json};

use crate::registry::{Facts, Registry, field, full};

const BOTTLES: [&str; 3] = ["minecraft:potion", "minecraft:splash_potion", "minecraft:lingering_potion"];
/// Where the recipes go. A letter follows, and a number that keeps their order.
const RECIPES: &str = "placebo:brewing_mixes/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Changes the bottle: `from` and `to` are items.
    Container,
    /// Changes the potion: `from` and `to` are potions.
    Potion,
}

/// `JsonMix`.
#[derive(Clone, Debug, PartialEq)]
pub struct Mix {
    pub kind: Kind,
    pub from: String,
    /// An item, a `#tag`, a list of items or one of NeoForge's own kinds.
    pub ingredient: Value,
    pub to: String,
}

pub static MIXES: Registry<Mix> = Registry::new("placebo:brewing_mixes", Mix::read).synced();

impl Mix {
    fn read(value: &Value, facts: &dyn Facts) -> Result<Self, String> {
        let text = |key: &str| field(value, key).and_then(Value::as_str).ok_or_else(|| format!("No key {key} in {value}"));
        let kind = match text("mix_type")?.to_lowercase().as_str() {
            "container" => Kind::Container,
            "potion" => Kind::Potion,
            other => return Err(format!("Unknown mix_type {other}")),
        };
        let known = |key: &str| {
            let id = full(text(key)?);
            let there = match kind {
                Kind::Container => facts.item(&id),
                Kind::Potion => facts.potion(&id),
            };
            if there { Ok(id) } else { Err(format!("Unknown registry key: {id}")) }
        };
        let (from, to) = (known("from")?, known("to")?);
        let reagent = field(value, "ingredient").ok_or_else(|| format!("No key ingredient in {value}"))?;
        // One recipe that the game can't read, and no world opens.
        if !facts.ingredient(reagent) {
            return Err(format!("Not an ingredient: {reagent}"));
        }
        Ok(Self { kind, from, ingredient: reagent.clone(), to })
    }

    /// The recipes that do the same: what's put in, which potions it may hold, and what comes out.
    fn recipes(&self, potions: &[String]) -> Vec<Value> {
        let recipe = |bottle: &str, from: Value, to: &str, potion: &str| {
            json!({
                "type": "minecraft:brewing",
                "input": {"item": bottle, "potion_contents": {"potions": from}},
                "reagent": {"item": self.ingredient},
                "output": {"id": to, "components": {"minecraft:potion_contents": {"potion": potion}}},
            })
        };
        match self.kind {
            Kind::Potion => BOTTLES.iter().map(|bottle| recipe(bottle, json!(self.from), bottle, &self.to)).collect(),
            Kind::Container if BOTTLES.contains(&self.from.as_str()) && self.to != "minecraft:air" => {
                potions.iter().map(|potion| recipe(&self.from, json!(potion), &self.to, potion)).collect()
            }
            // Nothing else fits in the slots for bottles, and no recipe can make nothing. So all it does is that its ingredient fits in the
            // slot on top.
            Kind::Container => vec![recipe(BOTTLES[0], json!([]), BOTTLES[0], "minecraft:water")],
        }
    }
}

/// Every potion there is, from when the mixes were read.
static POTIONS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub(crate) fn potions(all: Vec<String>) {
    *POTIONS.lock().unwrap_or_else(PoisonError::into_inner) = all;
}

/// The files for the mixes that were read just now: `recipe/<id>` and what's in it.
pub fn files() -> Vec<(String, Vec<u8>)> {
    let potions = POTIONS.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let mixes = MIXES.with_next(|loaded| loaded.iter().map(|(_, mix)| mix.clone()).collect::<Vec<_>>()).unwrap_or_default();
    let mut files = Vec::new();
    for (place, mix) in mixes.iter().enumerate() {
        let kind = if mix.kind == Kind::Container { 'c' } else { 'p' };
        for (one, recipe) in mix.recipes(&potions).into_iter().enumerate() {
            files.push((format!("recipe/{RECIPES}{kind}{place:06}_{one:04}"), recipe.to_string().into_bytes()));
        }
    }
    files
}

/// Where a recipe comes among all of them: `changes_bottle` when another item comes out than went in.
pub fn rank(id: &str, changes_bottle: bool) -> u8 {
    match id.strip_prefix(RECIPES) {
        None if changes_bottle => 0,
        Some(ours) if ours.starts_with('c') => 1,
        None => 2,
        Some(_) => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Trusted;

    #[test]
    fn a_potion_mix_is_for_all_three_bottles() {
        let mix = Mix::read(&json!({"mix_type": "potion", "from": "awkward", "ingredient": "stick", "to": "luck"}), &Trusted).unwrap();
        assert_eq!(mix.from, "minecraft:awkward");
        let recipes = mix.recipes(&[]);
        assert_eq!(recipes.len(), 3);
        assert_eq!(recipes[1]["input"], json!({"item": "minecraft:splash_potion", "potion_contents": {"potions": "minecraft:awkward"}}));
        assert_eq!(recipes[1]["output"]["id"], "minecraft:splash_potion");
    }

    #[test]
    fn a_container_mix_keeps_the_potion() {
        let mix = Mix::read(&json!({"mix_type": "container", "from": "potion", "ingredient": ["stick"], "to": "apple"}), &Trusted).unwrap();
        let recipes = mix.recipes(&["minecraft:water".into(), "minecraft:luck".into()]);
        assert_eq!(recipes[1]["output"], json!({"id": "minecraft:apple", "components": {"minecraft:potion_contents": {"potion": "minecraft:luck"}}}));
        assert!(Mix::read(&json!({"mix_type": "POTION", "from": "a", "ingredient": "stick", "to": "b"}), &Trusted).is_ok());
        assert!(Mix::read(&json!({"mix_type": "potion", "from": "a", "ingredient": null, "to": "b"}), &Trusted).is_err());
    }

    #[test]
    fn what_the_game_cant_read_gives_no_recipe() {
        let nothing = Mix::read(&json!({"mix_type": "container", "from": "potion", "ingredient": "stick", "to": "air"}), &Trusted).unwrap();
        let recipes = nothing.recipes(&["minecraft:water".into()]);
        assert_eq!((recipes.len(), &recipes[0]["output"]["id"]), (1, &json!("minecraft:potion")));
        assert_eq!(recipes[0]["input"]["potion_contents"]["potions"], json!([]));
    }

    #[test]
    fn minecrafts_own_come_first() {
        let mut ids = [("placebo:brewing_mixes/p000000_0000", false), ("minecraft:brewing/luck", false), ("placebo:brewing_mixes/c000001_0000", true), ("minecraft:brewing/splash", true)];
        ids.sort_by_key(|(id, changes)| rank(id, *changes));
        assert_eq!(ids.map(|(id, _)| id), ["minecraft:brewing/splash", "placebo:brewing_mixes/c000001_0000", "minecraft:brewing/luck", "placebo:brewing_mixes/p000000_0000"]);
    }
}
