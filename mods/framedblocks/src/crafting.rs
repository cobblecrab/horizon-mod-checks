//! The two kinds of recipes for a crafting table that only this mod has: turning a shape into its other way up with a wrench
//! (`ShapeRotationRecipe`), and giving a frame its camos (`CamoApplicationRecipe`).
use crate::camo::{self, Camo};
use crate::entity;
use crate::fluid;
use crate::settings;
use crate::states;
use crate::tables::tables;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

use mod_api::serde_json::{Value, json};
use mod_api::{
    Component, Compound, CraftingGrid, CraftingRecipeCodec, CraftingRecipeKindV2, CraftingRemainders, Host, HostBlockStates, Identifier, ItemKey,
    ItemStack, LoopContext, Registrar, Tag,
};

pub const ROTATE: &str = "framedblocks:rotate_shape";
pub const APPLY: &str = "framedblocks:apply_camo";

/// What a recipe can't ask while somebody is crafting.
#[derive(Debug, Default)]
struct Known {
    items: HashMap<String, ItemKey>,
    /// What is in each tag: far from the world's start (regions) a recipe that asks Horizon for a tag gets no answer.
    tags: HashMap<String, HashSet<ItemKey>>,
    /// Each framed block's item, with whether it takes two camos.
    frames: HashMap<ItemKey, bool>,
    /// The camo each item makes, as it is kept in an item.
    camos: HashMap<ItemKey, Tag>,
    /// Those that make a fluid.
    fluids: HashSet<ItemKey>,
}

static KNOWN: RwLock<Option<Arc<Known>>> = RwLock::new(None);

fn known() -> Option<Arc<Known>> {
    KNOWN.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The tags or the settings aren't what they were.
pub fn forget() {
    *KNOWN.write().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn on_server(host: &dyn Host) {
    if known().is_none() {
        *KNOWN.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(Known::read(host)));
    }
}

impl Known {
    fn read(host: &dyn Host) -> Self {
        let mut known = Self::default();
        for item in host.item_keys() {
            known.items.insert(item.id(host), item);
            if let Some(camo) = camo_of(host, &ItemStack::of(item)) {
                known.camos.insert(item, Tag::Compound(camo.write(&host.block_states())));
                if camo.fluid().is_some() {
                    known.fluids.insert(item);
                }
            }
        }
        let tags = host.tags();
        for name in tags.item_tag_names().unwrap_or_default() {
            if let Some(items) = tags.key(&name).and_then(|key| tags.items(key)) {
                known.tags.insert(name.to_string(), items.into_iter().collect());
            }
        }
        let frames = tables().blocks.iter().filter(|block| !block.kind.is_empty());
        known.frames = frames.filter_map(|block| Some((*known.items.get(block.item)?, block.two_camos_in_recipe()))).collect();
        known
    }

    /// `Ingredient.test`.
    fn is(&self, ingredient: &[String], stack: &ItemStack) -> bool {
        ingredient.iter().any(|name| match name.strip_prefix('#') {
            Some(tag) => self.tags.get(tag).is_some_and(|items| items.contains(&stack.item())),
            None => self.items.get(name) == Some(&stack.item()),
        })
    }
}

/// A frame's item like this one, with these camos.
#[cfg(feature = "jei")]
pub fn filled(host: &dyn Host, frame: &ItemStack, camos: &[Option<Camo>]) -> Option<ItemStack> {
    let camos = camos.iter().map(|camo| camo.as_ref().map_or_else(empty, |camo| Tag::Compound(camo.write(&host.block_states())))).collect();
    let mut stack = one_of(frame);
    stack.set(&Camos, camos).ok()?;
    Some(stack)
}

/// The camo that an item makes in a crafting grid.
pub fn camo_of(host: &dyn Host, stack: &ItemStack) -> Option<Camo> {
    fluid::in_crafting(host, stack).or_else(|| {
        let state = host.item_block(stack.item()).and_then(|block| host.block_state_default(block))?;
        // Another mod's kind of camo can't be crafted: the original's have no `getCraftingHandler` of themselves.
        let one = states::known(state).is_none() && camo::kind_for(host, stack).is_none() && entity::refused(host, state).is_none();
        one.then(|| Camo::block(state))
    })
}

/// An ingredient: the name of an item, `#` with the name of a tag, or a list of items.
fn ingredient(json: &Value, name: &str) -> Result<Vec<String>, String> {
    let one = |value: &Value| {
        let written = value.as_str().ok_or(format!("{name} is no item or tag"))?;
        let (tag, id) = written.strip_prefix('#').map_or(("", written), |id| ("#", id));
        Ok(format!("{tag}{}", Identifier::parse(id).map_err(|error| format!("{name}: {error:?}"))?))
    };
    match json.get(name).ok_or(format!("{name} is missing"))? {
        Value::Array(all) if !all.is_empty() => all.iter().map(one).collect(),
        value => Ok(vec![one(value)?]),
    }
}

/// How [`ingredient`] reads it.
fn written(ingredient: &[String]) -> Value {
    if let [one] = ingredient { json!(one) } else { json!(ingredient) }
}

fn parse(json: &str) -> Result<Value, String> {
    mod_api::serde_json::from_str(json).map_err(|error| error.to_string())
}

struct Rotate;

/// The tool, the block, and what comes out with how many.
type Turned = (Vec<String>, Vec<String>, String, u32);

impl CraftingRecipeKindV2 for Rotate {
    type Value = Turned;

    fn codec(&self) -> Option<CraftingRecipeCodec<Turned>> {
        Some(CraftingRecipeCodec::wire())
    }

    fn decode(&self, json: &str) -> Result<Turned, String> {
        let json = parse(json)?;
        let result = json.get("result").ok_or("result is missing")?;
        if result.get("components").is_some() {
            return Err("a result with components can't be made".into());
        }
        let id = result.as_str().or_else(|| result.get("id")?.as_str()).ok_or("result has no id")?;
        let id = Identifier::parse(id).map_err(|error| format!("result: {error:?}"))?.to_string();
        let count = result.get("count").map_or(Some(1), Value::as_u64).filter(|count| (1..=99).contains(count)).ok_or("result has a wrong count")?;
        Ok((ingredient(&json, "tool")?, ingredient(&json, "block")?, id, count as u32))
    }

    fn write(&self, (tool, block, result, count): &Turned) -> Result<String, String> {
        Ok(json!({ "tool": written(tool), "block": written(block), "result": { "id": result, "count": count } }).to_string())
    }

    /// `ShapelessRecipe.matches`: the two of them in any place, and nothing else.
    fn matches(&self, _: &dyn LoopContext, (tool, block, ..): &Turned, grid: CraftingGrid) -> bool {
        let mut stacks = grid.cells.iter().flatten();
        let (Some(first), Some(second), None, Some(known)) = (stacks.next(), stacks.next(), stacks.next(), known()) else {
            return false;
        };
        let is = |a, b| known.is(tool, a) && known.is(block, b);
        is(first, second) || is(second, first)
    }

    /// The original gives an empty frame (`ShapelessRecipe.assemble`). Here what is in the block stays in it: the pack owner said so (map,
    /// D106).
    fn assemble(&self, _: &dyn LoopContext, (tool, _, result, count): &Turned, grid: CraftingGrid) -> Option<ItemStack> {
        let known = known()?;
        let mut turned = ItemStack::new(*known.items.get(result)?, *count)?;
        let block = grid.cells.iter().flatten().find(|stack| !known.is(tool, stack));
        if let Some(parts) = block.and_then(ItemStack::components) {
            turned.apply_components(parts.as_nbt()).ok()?;
        }
        Some(turned)
    }

    fn remaining_items(&self, _: &dyn CraftingRemainders, (tool, ..): &Turned, grid: CraftingGrid) -> Option<Vec<Option<ItemStack>>> {
        let known = known()?;
        Some(grid.cells.iter().map(|cell| cell.as_ref().filter(|stack| known.is(tool, stack)).map(one_of)).collect())
    }
}

/// `ItemStack.copyWithCount(1)`.
fn one_of(stack: &ItemStack) -> ItemStack {
    let mut stack = stack.clone();
    let _ = stack.set_count(1);
    stack
}

struct Apply;

/// The places of a grid of two by two: the frame, the tool, and the two camos.
struct Places<'a> {
    at: [usize; 4],
    frame: &'a ItemStack,
    tool: &'a ItemStack,
    camos: [Option<&'a ItemStack>; 2],
}

impl<'a> Places<'a> {
    /// Wherever in the grid it lies, as `CraftingInput` cuts off what is empty all around.
    fn find(grid: &'a CraftingGrid) -> Option<Self> {
        let (width, height) = (grid.width as usize, grid.height as usize);
        let filled = |x: usize, y: usize| grid.cells[y * width + x].is_some();
        let left = (0..width).find(|x| (0..height).any(|y| filled(*x, y)))?;
        let top = (0..height).find(|y| (0..width).any(|x| filled(x, *y)))?;
        let right = (0..width).rfind(|x| (0..height).any(|y| filled(*x, y)))?;
        let bottom = (0..height).rfind(|y| (0..width).any(|x| filled(x, *y)))?;
        if (right - left, bottom - top) != (1, 1) {
            return None;
        }
        let at = [top * width + left, top * width + right, bottom * width + left, bottom * width + right];
        let [frame, tool, one, two] = at.map(|at| grid.cells[at].as_ref());
        Some(Self { at, frame: frame?, tool: tool?, camos: [one, two] })
    }
}

/// `framedblocks:camo_list`, as it is saved.
struct Camos;

impl Component for Camos {
    type Value = Vec<Tag>;
    fn id(&self) -> &str {
        "framedblocks:camo_list"
    }
    fn decode(&self, value: &Tag) -> Option<Vec<Tag>> {
        if let Tag::List(camos) = value { Some(camos.clone()) } else { None }
    }
    fn encode(&self, value: Vec<Tag>) -> Tag {
        Tag::List(value)
    }
}

fn empty() -> Tag {
    Tag::Compound(Compound::from([("type".into(), Tag::String(camo::EMPTY.into()))]))
}

/// What the frame's item gets to hold; `None`: this isn't the recipe.
fn applied(known: &Known, tool: &[String], places: &Places<'_>) -> Option<Vec<Tag>> {
    if !known.is(tool, places.tool) {
        return None;
    }
    let two = *known.frames.get(&places.frame.item())?;
    let mut camos = Vec::new();
    for stack in places.camos.into_iter().flatten() {
        camos.push(known.camos.get(&stack.item())?.clone());
    }
    match (two, places.camos) {
        (_, [None, None]) | (false, [Some(_), Some(_)]) => return None,
        (true, [None, Some(_)]) => camos.insert(0, empty()),
        _ => {}
    }
    Some(camos)
}

impl CraftingRecipeKindV2 for Apply {
    /// The tool that puts it on.
    type Value = Vec<String>;

    fn codec(&self) -> Option<CraftingRecipeCodec<Vec<String>>> {
        Some(CraftingRecipeCodec::wire())
    }

    fn decode(&self, json: &str) -> Result<Vec<String>, String> {
        ingredient(&parse(json)?, "copy_tool")
    }

    fn write(&self, tool: &Vec<String>) -> Result<String, String> {
        Ok(json!({ "copy_tool": written(tool) }).to_string())
    }

    fn matches(&self, _: &dyn LoopContext, tool: &Vec<String>, grid: CraftingGrid) -> bool {
        let Some((places, known)) = Places::find(&grid).zip(known()) else { return false };
        applied(&known, tool, &places).is_some()
    }

    fn assemble(&self, _: &dyn LoopContext, tool: &Vec<String>, grid: CraftingGrid) -> Option<ItemStack> {
        let places = Places::find(&grid)?;
        let camos = applied(&*known()?, tool, &places)?;
        let mut stack = one_of(places.frame);
        stack.set(&Camos, camos).ok()?;
        Some(stack)
    }

    fn remaining_items(&self, context: &dyn CraftingRemainders, _: &Vec<String>, grid: CraftingGrid) -> Option<Vec<Option<ItemStack>>> {
        let places = Places::find(&grid)?;
        let mut rest: Vec<_> = (0..grid.cells.len()).map(|cell| context.default_remainder(cell)).collect();
        let [_, tool, one, two] = places.at;
        rest[tool].get_or_insert_with(|| places.tool.clone());
        let consumed = settings::server().consume_camo;
        for (at, camo) in [one, two].into_iter().zip(places.camos) {
            // An emptied bucket stays.
            let fluid = camo.is_some_and(|camo| known().is_some_and(|known| known.fluids.contains(&camo.item())));
            if !(consumed && fluid) {
                rest[at] = camo.filter(|_| !consumed).map(one_of);
            }
        }
        Some(rest)
    }
}

pub fn register(registrar: &mut dyn Registrar) {
    registrar.register_crafting_recipe_serializer_v2(ROTATE, Rotate);
    registrar.register_crafting_recipe_serializer_v2(APPLY, Apply);
}

#[cfg(test)]
#[path = "crafting_tests.rs"]
mod tests;
