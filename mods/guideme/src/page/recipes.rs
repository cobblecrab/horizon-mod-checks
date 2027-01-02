//! The recipes on a page, `RecipeCompiler`, `VanillaRecipes` and `LytStandardRecipeBox`.
use super::attributes::plain;
use super::compile::{Compiler, Done, Parent, Sink};
use super::tags::words;
use crate::layout::rect::{Sides, Size};
use crate::layout::tree::{Block, BlockId, Kind as Shown, Owner, Place, Shape, Slot};
use crate::md::Node;
use crate::style;
use mod_api::{ItemStack, Text};
use std::sync::Arc;

/// Every item that fits in one place of a recipe, shown in turn.
pub type Stacks = Vec<ItemStack>;

/// The kinds of recipes that can be shown, in the order they are looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Crafting,
    Blasting,
    Smelting,
    Smithing,
    /// Of another mod, or one the original doesn't show.
    Other,
}

/// `RecipeDisplay`, as far as a page shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum Display {
    /// Places in rows, and how many stand in a row. None is a place that stays empty.
    Shaped {
        width: usize,
        slots: Vec<Option<Stacks>>,
    },
    Shapeless(Vec<Stacks>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub id: String,
    pub kind: Kind,
    /// `isSpecial`: such as the one for fireworks, only shown when nothing else makes the item.
    pub special: bool,
    /// How a crafting recipe looks. Some look different for each number of items.
    pub displays: Vec<Display>,
    /// The ingredients of one that isn't made by crafting. Places that take nothing aren't in it.
    pub inputs: Vec<Stacks>,
    /// What the first display that makes something makes.
    pub output: Option<Stacks>,
}

const ORDER: [Kind; 4] = [
    Kind::Crafting,
    Kind::Blasting,
    Kind::Smelting,
    Kind::Smithing,
];

impl Compiler<'_> {
    /// `<Recipe id="..." />`.
    pub fn recipe(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let fallback = plain(node, "fallbackText")?;
        let Some(id) = self.id(sink, node, "id")? else {
            return Ok(());
        };
        let Some(recipe) = self.game.recipe(&id) else {
            return match fallback {
                None => self.wrong(sink, &format!("Couldn't find recipe {id}"), node),
                fallback => self.instead(fallback, parent),
            };
        };
        if recipe.kind == Kind::Other {
            return self.missing(
                fallback,
                &format!("Couldn't find a handler for recipe {id}"),
                node,
                parent,
            );
        }
        for block in self.boxes(&recipe) {
            self.append_from(parent, block, node)?;
        }
        Ok(())
    }

    /// `<RecipeFor id="..." />`: one recipe that makes an item.
    pub fn recipe_for(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let fallback = plain(node, "fallbackText")?;
        let Some(id) = self.item_id(sink, node)? else {
            return Ok(());
        };
        let recipes = self.game.recipes_for(&id);
        for kind in ORDER {
            for special in [false, true] {
                for recipe in recipes
                    .iter()
                    .filter(|recipe| recipe.kind == kind && recipe.special == special)
                {
                    if let Some(block) = self.boxes(recipe).first() {
                        return self.append_from(parent, *block, node);
                    }
                }
            }
        }
        self.missing(
            fallback,
            &format!("Couldn't find recipe for {id}"),
            node,
            parent,
        )
    }

    /// `<RecipesFor id="..." />`: all of them.
    pub fn recipes_for(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let fallback = plain(node, "fallbackText")?;
        let Some(id) = self.item_id(Sink::Blocks(parent), node)? else {
            return Ok(());
        };
        let mut any = false;
        for recipe in self.game.recipes_for(&id) {
            for block in self.boxes(&recipe) {
                self.append_from(parent, block, node)?;
                any = true;
            }
        }
        if any {
            Ok(())
        } else {
            self.instead(fallback, parent)
        }
    }

    fn missing(
        &mut self,
        fallback: Option<&str>,
        why: &str,
        node: &Node,
        parent: Parent<'_>,
    ) -> Done {
        if fallback.is_some() {
            return self.instead(fallback, parent);
        }
        if self.game.hides_missing_recipes() {
            Ok(())
        } else {
            self.wrong(Sink::Blocks(parent), why, node)
        }
    }

    /// `fallbackText`: what to say when there is no recipe.
    fn instead(&mut self, text: Option<&str>, parent: Parent<'_>) -> Done {
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            return Ok(());
        };
        let paragraph = self.out.block(Block::text());
        self.out.text(Owner::Block(paragraph), text);
        self.append(parent, paragraph)
    }

    /// How a recipe looks: none, one or more boxes.
    fn boxes(&mut self, recipe: &Arc<Recipe>) -> Vec<BlockId> {
        let (title, station) = match recipe.kind {
            Kind::Crafting => {
                let shapes = recipe.displays.iter().map(|display| match display {
                    Display::Shaped { width, slots } => (words("Crafting"), *width, slots.clone()),
                    Display::Shapeless(slots) => (
                        words("ShapelessCrafting"),
                        slots.len().min(3),
                        // Always whole rows of up to three.
                        slots
                            .iter()
                            .cloned()
                            .map(Some)
                            .chain(std::iter::repeat(None))
                            .take(slots.len().min(3) * slots.len().div_ceil(3))
                            .collect(),
                    ),
                });
                return shapes
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|(title, width, slots)| {
                        self.recipe_box(&title, "minecraft:crafting_table", width, slots, recipe)
                    })
                    .collect();
            }
            Kind::Smelting => (words("Smelting"), "minecraft:furnace"),
            Kind::Blasting => (words("Blasting"), "minecraft:blast_furnace"),
            Kind::Smithing => (
                Text::translate("block.minecraft.smithing_table", Vec::new()),
                "minecraft:smithing_table",
            ),
            Kind::Other => return Vec::new(),
        };
        let slots: Vec<Option<Stacks>> = recipe.inputs.iter().cloned().map(Some).collect();
        vec![self.recipe_box(&title, station, slots.len(), slots, recipe)]
    }

    fn row(&mut self, children: Vec<BlockId>) -> BlockId {
        let row = self.out.block(Block::holder(Shape::Row { wrap: false }));
        if let Some(holder) = self.out.holder_mut(row) {
            (holder.gap, holder.place) = (2, Place::Center);
        }
        children
            .into_iter()
            .for_each(|child| self.out.append(Some(row), child));
        row
    }

    fn slot_grid(&mut self, width: usize, stacks: Vec<Option<Stacks>>) -> BlockId {
        let slots: Vec<Option<BlockId>> = stacks
            .into_iter()
            .map(|stacks| {
                stacks.map(|stacks| {
                    self.out.block(Block::new(Shown::Slot(Slot {
                        stacks,
                        large: false,
                    })))
                })
            })
            .collect();
        // In Java each column is filled from top to bottom before the next, and that is the order of the children.
        let mut order: Vec<(usize, BlockId)> = slots
            .iter()
            .enumerate()
            .filter_map(|(at, slot)| Some((at, (*slot)?)))
            .collect();
        if width > 0 {
            order.sort_by_key(|(at, _)| (at % width, at / width));
        }
        let grid = self
            .out
            .block(Block::holder(Shape::SlotGrid { width, slots }));
        order
            .into_iter()
            .for_each(|(_, slot)| self.out.append(Some(grid), slot));
        grid
    }

    fn recipe_box(
        &mut self,
        title: &Text,
        station: &str,
        width: usize,
        slots: Vec<Option<Stacks>>,
        recipe: &Recipe,
    ) -> BlockId {
        let icon = self.out.block(Block::new(Shown::Item(
            self.game.item(station, None).stack,
            0.5,
        )));
        let words = self.out.block(Block {
            style: style::RECIPE_TYPE,
            ..Block::text()
        });
        let title = self.game.say(title);
        self.out.text(Owner::Block(words), title);
        let head = self.row(vec![icon, words]);
        let input = self.slot_grid(width, slots);
        let arrow = self.out.block(Block::new(Shown::Sprite(
            "guideme:recipe_arrow",
            Size { w: 24, h: 17 },
        )));
        let mut line = vec![input, arrow];
        if let Some(output) = &recipe.output {
            line.push(self.slot_grid(1, vec![Some(output.clone())]));
        }
        let line = self.row(line);
        let whole = self.out.block(Block::holder(Shape::Column));
        if let Some(holder) = self.out.holder_mut(whole) {
            (holder.gap, holder.padding, holder.panel) = (2, Sides::all(5), true);
        }
        self.out.append(Some(whole), head);
        self.out.append(Some(whole), line);
        whole
    }
}
