//! What the framing saws can make: `FramingSawRecipe`, `FramingSawRecipeCache` and `FramingSawRecipeCalculation` of the original.
use crate::ID;
use crate::carried;
use crate::tables::tables;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use mod_api::{Host, Ingredient, ItemKey, ItemStack, Registrar};

/// The kind of recipe, and the name it is written with.
pub const RECIPES: &str = "framedblocks:frame";
/// Besides the block that is cut up.
pub const ADDITIVES: usize = 3;
/// The slot of the block that is cut up, those of the additives after it, and the one for what comes out.
pub const INPUT: usize = 0;
pub const RESULT: usize = ADDITIVES + 1;
pub const SLOTS: usize = RESULT + 1;

pub type Stack = Option<ItemStack>;

pub struct Additive {
    pub ingredient: Ingredient,
    pub items: Vec<ItemKey>,
    pub count: i32,
    /// The tag it was written as.
    pub tag: Option<String>,
}

pub struct Recipe {
    pub id: String,
    pub material: i32,
    pub additives: Vec<Additive>,
    pub result: ItemStack,
    /// How many of the result go in one slot.
    pub most: i32,
}

/// Why a recipe can't be made, in the order the original counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Success,
    CamoPresent,
    MaterialValue,
    MaterialLcm,
    OutputSize,
    Missing(usize),
    Unexpected(usize),
    Incorrect(usize),
    Insufficient(usize),
}

impl Fit {
    pub fn number(self) -> i32 {
        let of = |kind: usize, slot: usize| (5 + kind * ADDITIVES + slot) as i32;
        match self {
            Self::Success => 0,
            Self::CamoPresent => 1,
            Self::MaterialValue => 2,
            Self::MaterialLcm => 3,
            Self::OutputSize => 4,
            Self::Missing(slot) => of(0, slot),
            Self::Unexpected(slot) => of(1, slot),
            Self::Incorrect(slot) => of(2, slot),
            Self::Insufficient(slot) => of(3, slot),
        }
    }

    pub fn from_number(number: i32) -> Option<Self> {
        let number = usize::try_from(number).ok()?;
        Some(match number {
            0 => Self::Success,
            1 => Self::CamoPresent,
            2 => Self::MaterialValue,
            3 => Self::MaterialLcm,
            4 => Self::OutputSize,
            _ => {
                let slot = (number - 5) % ADDITIVES;
                match (number - 5) / ADDITIVES {
                    0 => Self::Missing(slot),
                    1 => Self::Unexpected(slot),
                    2 => Self::Incorrect(slot),
                    3 => Self::Insufficient(slot),
                    _ => return None,
                }
            }
        })
    }

    /// The last part of its message's name.
    pub fn name(self) -> String {
        match self {
            Self::Success => "success".into(),
            Self::CamoPresent => "camo_present".into(),
            Self::MaterialValue => "material_value".into(),
            Self::MaterialLcm => "material_lcm".into(),
            Self::OutputSize => "output_size".into(),
            Self::Missing(slot) => format!("missing_additive_{slot}"),
            Self::Unexpected(slot) => format!("unexpected_additive_{slot}"),
            Self::Incorrect(slot) => format!("incorrect_additive_{slot}"),
            Self::Insufficient(slot) => format!("insufficient_additive_{slot}"),
        }
    }
}

fn lcm(a: i64, b: i64) -> i64 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    if x == 0 { 0 } else { a / x * b }
}

/// How many of everything one turn takes and gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    value: i64,
    material: i64,
    lcm: i64,
}

impl Turn {
    /// `value`: how much material is in one of the blocks that are cut up.
    pub fn new(recipe: &Recipe, value: i32) -> Self {
        let (value, material) = (i64::from(value), i64::from(recipe.material));
        Self { value, material, lcm: lcm(value, material) }
    }

    pub fn input(self) -> i32 {
        (self.lcm / self.value) as i32
    }

    pub fn output(self, recipe: &Recipe) -> i32 {
        (self.lcm / self.material * i64::from(recipe.result.count())) as i32
    }

    pub fn additive(self, additive: &Additive) -> i32 {
        ((self.lcm / self.material) as i32).wrapping_mul(additive.count)
    }
}

impl Recipe {
    /// `matchWithResult`. `value`: of one block of the input; `camos`: there is something in it.
    fn fit(&self, input: Option<(i32, bool)>, value: i32, additives: [Option<(i32, bool)>; ADDITIVES]) -> Fit {
        let Some((count, camos)) = input else { return Fit::MaterialValue };
        if camos {
            return Fit::CamoPresent;
        }
        let total = value.wrapping_mul(count);
        if total < self.material {
            return Fit::MaterialValue;
        }
        let turn = Turn::new(self, value);
        if turn.lcm > i64::from(total) {
            return Fit::MaterialLcm;
        }
        if turn.output(self) > self.most {
            return Fit::OutputSize;
        }
        for (slot, there) in additives.into_iter().enumerate() {
            match (there, self.additives.get(slot)) {
                (None, None) => {}
                (Some(_), None) => return Fit::Unexpected(slot),
                (None, Some(_)) => return Fit::Missing(slot),
                (Some((_, false)), Some(_)) => return Fit::Incorrect(slot),
                (Some((count, true)), Some(additive)) if count < turn.additive(additive) => return Fit::Insufficient(slot),
                _ => {}
            }
        }
        Fit::Success
    }

    pub fn result(&self, count: i32) -> Stack {
        let mut stack = self.result.clone();
        stack.set_count(u32::try_from(count).ok()?).ok()?;
        Some(stack)
    }
}

/// Everything the saws can make, in the order their windows show it.
#[derive(Default)]
pub struct Saw {
    pub recipes: Vec<Recipe>,
    /// How much material is in a block.
    values: HashMap<ItemKey, i32>,
    by_result: HashMap<ItemKey, usize>,
    by_name: HashMap<String, usize>,
}

impl Saw {
    fn read(host: &dyn Host) -> Self {
        let mut found: Vec<(String, usize, bool, Recipe)> =
            host.recipes_of_type(RECIPES).iter().filter_map(|recipe| read(host, &recipe.id, &recipe.json)).collect();
        found.sort_by(|(a, a_block, ..), (b, b_block, ..)| spaces(a, b).then(a_block.cmp(b_block)));
        let mut saw = Self::default();
        for (_, _, disabled, recipe) in found {
            saw.add(recipe, disabled);
        }
        saw
    }

    pub(crate) fn add(&mut self, recipe: Recipe, disabled: bool) {
        let item = recipe.result.item();
        self.values.insert(item, recipe.material / recipe.result.count().max(1) as i32);
        // Only what its result is worth counts.
        if !disabled {
            self.by_result.insert(item, self.recipes.len());
            self.by_name.insert(recipe.id.clone(), self.recipes.len());
            self.recipes.push(recipe);
        }
    }

    /// -1 for what the saw can't cut.
    pub fn value(&self, item: ItemKey) -> i32 {
        self.values.get(&item).copied().unwrap_or(-1)
    }

    /// Every block it can cut.
    #[cfg(feature = "jei")]
    pub fn cuts(&self, host: &dyn Host) -> Vec<ItemKey> {
        let mut all: Vec<_> = self.values.keys().copied().collect();
        all.sort_by_cached_key(|item| item.id(host));
        all
    }

    /// Which recipe makes it.
    pub fn making(&self, item: ItemKey) -> Option<usize> {
        self.by_result.get(&item).copied()
    }

    pub fn named(&self, id: &str) -> Option<usize> {
        self.by_name.get(id).copied()
    }

    /// Its own recipe wants something besides the material, which is gone when it's cut up.
    pub fn has_additives(&self, item: ItemKey) -> bool {
        self.making(item).is_some_and(|at| !self.recipes[at].additives.is_empty())
    }

    pub fn fit(&self, host: &dyn Host, recipe: &Recipe, slots: &[Stack]) -> Fit {
        let at = |slot: usize| slots.get(slot).and_then(Option::as_ref);
        let input = at(INPUT).map(|stack| (stack.count() as i32, carried::camos(host, stack).iter().any(Option::is_some)));
        let value = at(INPUT).map_or(-1, |stack| self.value(stack.item()));
        let additives = std::array::from_fn(|slot| {
            let stack = at(slot + 1)?;
            Some((stack.count() as i32, recipe.additives.get(slot).is_some_and(|additive| additive.ingredient.test(host, stack))))
        });
        recipe.fit(input, value, additives)
    }

    pub fn turn(&self, recipe: &Recipe, input: &ItemStack) -> Turn {
        Turn::new(recipe, self.value(input.item()))
    }
}

/// The original's own blocks first, then those of others by the name of their mod.
fn spaces(a: &str, b: &str) -> Ordering {
    (a != ID).cmp(&(b != ID)).then_with(|| a.cmp(b))
}

/// A recipe, with the mod its result is from, that one's place among our blocks, and whether it is turned off.
fn read(host: &dyn Host, id: &str, json: &mod_api::serde_json::Value) -> Option<(String, usize, bool, Recipe)> {
    let wrong = |what: &str| say!("[{ID}] the recipe {id} for the framing saw {what}");
    let int = |json: &mod_api::serde_json::Value, name: &str| json.get(name)?.as_i64().and_then(|value| i32::try_from(value).ok());
    let Some(material) = int(json, "material").filter(|material| *material > 0) else {
        wrong("doesn't say how much material it takes");
        return None;
    };
    let Ok(Some(result)) = host.recipe_result(&json.get("result")?.to_string()) else {
        wrong("has no result");
        return None;
    };
    let written = json.get("result")?;
    let item = written.as_str().or_else(|| written.get("id")?.as_str())?;
    let Some(block) = tables().blocks.iter().position(|block| block.item == item && !block.kind.is_empty()) else {
        wrong("doesn't make a framed block");
        return None;
    };
    let mut additives = Vec::new();
    for additive in json.get("additives").and_then(|additives| additives.as_array()).into_iter().flatten() {
        let (Some(count), Some(written)) = (int(additive, "count").filter(|count| *count > 0), additive.get("ingredient")) else {
            wrong("has an additive without a count");
            return None;
        };
        let Ok(Some(ingredient)) = host.recipe_ingredient(&written.to_string()) else {
            wrong("has an additive that isn't there");
            return None;
        };
        let tag = written.as_str().and_then(|written| written.strip_prefix('#')).map(str::to_owned);
        let items = ingredient.item_keys(host).map(|items| items.to_vec()).unwrap_or_default();
        additives.push(Additive { ingredient, items, count, tag });
    }
    if additives.len() > ADDITIVES {
        wrong("has too many additives");
        return None;
    }
    let most = host.max_stack_size(result.item()).unwrap_or(64) as i32;
    let disabled = json.get("disabled").and_then(|disabled| disabled.as_bool()).unwrap_or(false);
    let space = item.split_once(':').map_or("minecraft", |(space, _)| space).to_owned();
    Some((space, block, disabled, Recipe { id: id.to_owned(), material, additives, result, most }))
}

/// Of the server and of the player's own game. Read when somebody asks, after the data packs changed.
static KNOWN: [Mutex<Option<Arc<Saw>>>; 2] = [const { Mutex::new(None) }; 2];

fn known(client: bool) -> std::sync::MutexGuard<'static, Option<Arc<Saw>>> {
    KNOWN[usize::from(client)].lock().unwrap_or_else(|e| e.into_inner())
}

pub fn saw(host: &dyn Host, client: bool) -> Arc<Saw> {
    if let Some(saw) = known(client).as_ref() {
        return saw.clone();
    }
    let saw = Arc::new(Saw::read(host));
    // Nothing there yet: ask again the next time.
    if !saw.values.is_empty() {
        *known(client) = Some(saw.clone());
    }
    saw
}

/// What was read last, for who can't ask the game.
pub fn last(client: bool) -> Option<Arc<Saw>> {
    known(client).clone()
}

pub fn forget(client: bool) {
    *known(client) = None;
}

pub fn register(registrar: &mut dyn Registrar) {
    registrar.register_recipe_type(RECIPES);
    registrar.register_raw_recipe_serializer(RECIPES, RECIPES);
}

#[cfg(test)]
#[path = "saw_tests.rs"]
mod tests;
