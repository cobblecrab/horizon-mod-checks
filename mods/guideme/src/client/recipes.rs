//! The game's recipes as a page shows them: what the `display()` of each kind of recipe in Java gives.
use crate::engine;
use crate::page::recipes::{Display, Kind, Recipe, Stacks};
use mod_api::serde_json::Value;
use mod_api::{
    ClientHost, Compound, Identifier, Ingredient, ItemStack, RecipeRule, RecipeTemplate,
    RecipeTrimPattern, Tag,
};
use std::collections::HashMap;
use std::sync::Arc;

/// The kinds the original has the server send.
pub const SENT: [(&str, Kind); 4] = [
    ("minecraft:crafting", Kind::Crafting),
    ("minecraft:blasting", Kind::Blasting),
    ("minecraft:smelting", Kind::Smelting),
    ("minecraft:smithing", Kind::Smithing),
];

/// Every recipe of the world, by its name and by what it makes.
#[derive(Default)]
pub struct Book {
    by_id: HashMap<String, Arc<Recipe>>,
    by_item: HashMap<String, Vec<Arc<Recipe>>>,
}

impl Book {
    pub fn read(host: &dyn ClientHost) -> Book {
        Book::of(host, |kind| host.recipes_of_type(kind))
    }

    /// `GuideOnStartup.runDatapackReload`: the recipes of the game and its mods, for a page that opens before any world.
    pub fn without_world(host: &dyn ClientHost) -> Book {
        Book::of(host, |kind| {
            let kind = kind.to_owned();
            engine::ask(host, move |engine| engine.recipes(&kind)).unwrap_or_default()
        })
    }

    fn of(host: &dyn ClientHost, recipes: impl Fn(&str) -> Arc<[mod_api::Recipe]>) -> Book {
        let make = Make { host };
        let mut book = Book::default();
        let mut all = Vec::new();
        for (name, kind) in SENT {
            for recipe in recipes(name).iter() {
                all.push(make.recipe(recipe, kind));
            }
        }
        // `Identifier.compareTo` looks at the path first.
        all.sort_by(|(a, _), (b, _)| parts(&a.id).cmp(&parts(&b.id)));
        for (recipe, makes) in all {
            let recipe = Arc::new(recipe);
            for item in makes {
                book.by_item.entry(item).or_default().push(recipe.clone());
            }
            book.by_id.insert(recipe.id.clone(), recipe);
        }
        book
    }

    pub fn recipe(&self, id: &str) -> Option<Arc<Recipe>> {
        self.by_id.get(id).cloned()
    }

    pub fn making(&self, item: &str) -> Vec<Arc<Recipe>> {
        self.by_item.get(item).cloned().unwrap_or_default()
    }
}

fn parts(id: &str) -> (&str, &str) {
    let (space, path) = id.split_once(':').unwrap_or(("minecraft", id));
    (path, space)
}

struct Make<'a> {
    host: &'a dyn ClientHost,
}

impl Make<'_> {
    /// The recipe, and the items it can make.
    fn recipe(&self, recipe: &mod_api::Recipe, kind: Kind) -> (Recipe, Vec<String>) {
        let mut made = Recipe {
            id: recipe.id.clone(),
            kind,
            special: false,
            displays: Vec::new(),
            inputs: Vec::new(),
            output: None,
        };
        let fixed = || recipe.results.iter().take(1).cloned().collect::<Stacks>();
        // What each display makes. `made.output` is the first of them that makes something.
        let mut outputs: Vec<Stacks> = Vec::new();
        match &recipe.rule {
            None => {
                let written = written(&recipe.json);
                let each = recipe.ingredients.iter().enumerate();
                let inputs: Vec<Stacks> = each
                    .map(|(at, one)| self.fitting(one, written.get(at).copied()))
                    .collect();
                if kind == Kind::Crafting {
                    made.displays = vec![self.grid(&recipe.json, inputs)];
                } else {
                    made.inputs = inputs;
                }
                outputs.push(fixed());
            }
            Some(RecipeRule::SmithingTransform {
                template,
                base,
                addition,
                result,
            }) => {
                let parts = [template.as_ref(), Some(base), addition.as_ref()];
                made.inputs = parts
                    .into_iter()
                    .flatten()
                    .map(|part| self.any(part))
                    .collect();
                outputs.push(self.template(result, result.count));
            }
            Some(RecipeRule::SmithingTrim {
                template,
                base,
                addition,
                pattern,
            }) => {
                let (base, material) = (self.any(base), self.any(addition));
                outputs.push(self.trimmed(&recipe.id, &base, &material, pattern));
                made.inputs = vec![self.any(template), base, material];
            }
            Some(RecipeRule::Transmute {
                input,
                material,
                min,
                max,
                add_count,
                result,
            }) => {
                let kept = self.any(input);
                let mut slots = vec![kept.clone()];
                for count in *min..=*max {
                    slots.push(self.any(material));
                    made.displays.push(Display::Shapeless(slots.clone()));
                    let more = if *add_count { count as u32 } else { 0 };
                    outputs.push(match &result.item {
                        Some(_) => self.template(result, result.count + more),
                        // It stays the item that went in.
                        None => {
                            let ids = kept.iter().map(|stack| stack.item().id(self.host));
                            ids.filter_map(|id| {
                                self.stack(&id, result.count + more, result.components.as_ref())
                            })
                            .collect()
                        }
                    });
                }
            }
            Some(RecipeRule::Dye { target, dye, .. }) => {
                let target = self.any(target);
                let mut dyes = self.any(dye);
                dyes.retain(|stack| self.dye(stack).is_some());
                let mixes = dyes
                    .iter()
                    .flat_map(|dye| target.iter().map(move |target| (target, dye)));
                let dyed = mixes.filter_map(|(target, dye)| {
                    let color = Tag::Int(color(&self.dye(dye)?));
                    self.with(target, "minecraft:dyed_color", color)
                });
                outputs.push(dyed.take(16).collect());
                made.displays = vec![Display::Shapeless(vec![target, dyes])];
            }
            Some(RecipeRule::Imbue {
                source,
                material,
                result,
            }) => {
                let around = Some(self.any(material));
                let mut slots = vec![around; 9];
                slots[4] = Some(self.potions(&self.any(source)));
                made.displays = vec![Display::Shaped { width: 3, slots }];
                outputs.push(self.potions(&self.template(result, result.count)));
            }
            // Fireworks and the like only say what to do when you have the things.
            Some(_) => made.special = true,
        }
        let mut makes = Vec::new();
        for stack in outputs.iter().flatten() {
            let item = stack.item().id(self.host);
            if !makes.contains(&item) {
                makes.push(item);
            }
        }
        made.output = outputs.into_iter().find(|output| !output.is_empty());
        (made, makes)
    }

    /// `ShapedCraftingRecipeDisplay` or the shapeless one.
    fn grid(&self, json: &Value, inputs: Vec<Stacks>) -> Display {
        let rows: Option<Vec<Vec<char>>> = json.get("pattern").and_then(|rows| {
            let rows = rows.as_array()?.iter();
            rows.map(|row| Some(row.as_str()?.chars().collect()))
                .collect()
        });
        match rows {
            Some(rows) => shaped(&rows, inputs),
            None => Display::Shapeless(inputs),
        }
    }

    /// Everything that fits, `Ingredient.display`.
    fn any(&self, ingredient: &Ingredient) -> Stacks {
        self.fitting(ingredient, None)
    }

    /// The same, with how the ingredient is written in the file. That one can ask for components.
    fn fitting(&self, ingredient: &Ingredient, written: Option<&Value>) -> Stacks {
        let patch = written
            .filter(|written| written["neoforge:ingredient_type"] == "neoforge:components")
            .and_then(|written| written.get("components"))
            .map(data);
        let one = |id: &String| self.stack(id, 1, patch.as_ref());
        if ingredient.order.is_empty() {
            let mut items: Vec<&String> = ingredient.items.iter().collect();
            items.sort();
            return items.into_iter().filter_map(one).collect();
        }
        ingredient.order.iter().filter_map(one).collect()
    }

    fn stack(&self, id: &str, count: u32, components: Option<&Tag>) -> Option<ItemStack> {
        if components.is_none() {
            let key = self.host.item_key(&Identifier::parse(id).ok()?)?;
            return ItemStack::new(key, count);
        }
        let mut saved = Compound::new();
        saved.insert("id".into(), Tag::String(id.into()));
        saved.insert("count".into(), Tag::Int(count as i32));
        if let Some(components) = components {
            saved.insert("components".into(), components.clone());
        }
        engine::ask(self.host, move |engine| engine.stack(&Tag::Compound(saved))).flatten()
    }

    fn template(&self, template: &RecipeTemplate, count: u32) -> Stacks {
        let id = template.item.as_deref();
        id.and_then(|id| self.stack(id, count, template.components.as_ref()))
            .into_iter()
            .collect()
    }

    /// The stack with one more component.
    fn with(&self, stack: &ItemStack, name: &str, value: Tag) -> Option<ItemStack> {
        let mut components = Compound::new();
        components.insert(name.into(), value);
        let id = stack.item().id(self.host);
        self.stack(&id, stack.count(), Some(&Tag::Compound(components)))
    }

    fn component(&self, stack: &ItemStack, name: &str) -> Option<Tag> {
        self.host.item_default_component(stack.item(), name)
    }

    fn dye(&self, stack: &ItemStack) -> Option<String> {
        match self.component(stack, "minecraft:dye")? {
            Tag::String(color) => Some(color.to_string_lossy()),
            _ => None,
        }
    }

    /// `WithAnyPotion`.
    fn potions(&self, stacks: &Stacks) -> Stacks {
        let mut all = Stacks::new();
        let known = engine::ask(self.host, |engine| engine.ids("minecraft:potion"));
        for potion in known.unwrap_or_default() {
            let mut contents = Compound::new();
            contents.insert("potion".into(), Tag::String(potion.as_str().into()));
            let contents = Tag::Compound(contents);
            let each = stacks.iter();
            all.extend(each.filter_map(|stack| {
                self.with(stack, "minecraft:potion_contents", contents.clone())
            }));
        }
        all
    }

    /// `SmithingTrimDemoSlotDisplay`: sixteen mixes by chance.
    fn trimmed(
        &self,
        id: &str,
        base: &Stacks,
        material: &Stacks,
        pattern: &RecipeTrimPattern,
    ) -> Stacks {
        let pattern = match pattern {
            RecipeTrimPattern::Reference(id) => Tag::String(id.as_str().into()),
            RecipeTrimPattern::Inline {
                asset_id,
                description,
                decal,
            } => {
                let mut inline = Compound::new();
                inline.insert("asset_id".into(), Tag::String(asset_id.as_str().into()));
                inline.insert("description".into(), description.clone());
                inline.insert("decal".into(), Tag::Byte(i8::from(*decal)));
                Tag::Compound(inline)
            }
            _ => return Stacks::new(),
        };
        if base.is_empty() || material.is_empty() {
            return Stacks::new();
        }
        let mut seed = id.bytes().fold(7u64, |seed, byte| {
            seed.wrapping_mul(1_099_511_628_211) ^ u64::from(byte)
        });
        let mut pick = |count: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % count
        };
        let mixes = std::iter::repeat_with(|| {
            let (base, material) = (&base[pick(base.len())], &material[pick(material.len())]);
            let material = self.component(material, "minecraft:provides_trim_material")?;
            let mut trim = Compound::new();
            trim.insert("material".into(), material);
            trim.insert("pattern".into(), pattern.clone());
            self.with(base, "minecraft:trim", Tag::Compound(trim))
        });
        mixes.take(256).flatten().take(16).collect()
    }
}

/// The ingredients as the recipe's file has them, in the order of the game.
fn written(json: &Value) -> Vec<&Value> {
    if let (Some(rows), Some(key)) = (json["pattern"].as_array(), json.get("key")) {
        let signs = rows.iter().filter_map(Value::as_str).flat_map(str::chars);
        return signs
            .filter(|sign| *sign != ' ')
            .map(|sign| &key[sign.encode_utf8(&mut [0; 4]) as &str])
            .collect();
    }
    match json.get("ingredients").and_then(Value::as_array) {
        Some(list) => list.iter().collect(),
        None => json.get("ingredient").into_iter().collect(),
    }
}

/// What a file says as the game's own data.
fn data(value: &Value) -> Tag {
    match value {
        Value::Null => Tag::Compound(Compound::new()),
        Value::Bool(yes) => Tag::Byte(i8::from(*yes)),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => i32::try_from(whole).map_or(Tag::Long(whole), Tag::Int),
            None => Tag::Double(number.as_f64().unwrap_or_default().to_bits()),
        },
        Value::String(text) => Tag::String(text.as_str().into()),
        Value::Array(list) => Tag::List(list.iter().map(data).collect()),
        Value::Object(map) => {
            let mut all = Compound::new();
            for (key, value) in map {
                all.insert(key.as_str().into(), data(value));
            }
            Tag::Compound(all)
        }
    }
}

/// `ShapedRecipePattern.shrink`, and the ingredients in their places.
fn shaped(rows: &[Vec<char>], inputs: Vec<Stacks>) -> Display {
    let full = |sign: &char| *sign != ' ';
    let mut used = rows.iter().map(|row| row.iter().any(full));
    let top = used.clone().take_while(|used| !used).count();
    let bottom = used.rposition(|used| used).map_or(top, |last| last + 1);
    let rows = &rows[top..bottom];
    let left = rows
        .iter()
        .filter_map(|row| row.iter().position(full))
        .min();
    let right = rows.iter().filter_map(|row| row.iter().rposition(full));
    let (left, right) = (left.unwrap_or(0), right.max().map_or(0, |last| last + 1));
    let mut inputs = inputs.into_iter();
    let mut slots = Vec::new();
    for row in rows {
        for at in left..right {
            let filled = row.get(at).is_some_and(full);
            slots.push(filled.then(|| inputs.next()).flatten());
        }
    }
    Display::Shaped {
        width: right - left,
        slots,
    }
}

/// `DyeColor.getTextureDiffuseColor`.
fn color(dye: &str) -> i32 {
    match dye {
        "orange" => 0xF9801D,
        "magenta" => 0xC74EBD,
        "light_blue" => 0x3AB3DA,
        "yellow" => 0xFED83D,
        "lime" => 0x80C71F,
        "pink" => 0xF38BAA,
        "gray" => 0x474F52,
        "light_gray" => 0x9D9D97,
        "cyan" => 0x169C9C,
        "purple" => 0x8932B8,
        "blue" => 0x3C44AA,
        "brown" => 0x835432,
        "green" => 0x5E7C16,
        "red" => 0xB02E26,
        "black" => 0x1D1D21,
        _ => 0xF9FFFE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_loses_its_empty_edges() {
        let rows = ["   ", " a ", " bc"].map(|row| row.chars().collect::<Vec<_>>());
        let Display::Shaped { width, slots } = shaped(&rows, vec![Stacks::new(); 3]) else {
            panic!("it has a pattern");
        };
        let filled: Vec<bool> = slots.iter().map(Option::is_some).collect();
        assert_eq!((width, filled), (2, vec![true, false, true, true]));
    }

    #[test]
    fn recipes_go_by_path_first() {
        assert!(parts("z:a") < parts("a:b"));
        assert!(parts("a:b") < parts("b:b"));
    }
}
