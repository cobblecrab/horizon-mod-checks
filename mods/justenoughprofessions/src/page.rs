//! The page in JEI: `NeoForgeProfessionPlugin` and `ProfessionCategory`.
use crate::jobs::{self, Entry};
use crate::{villager, words};
use jei::api::*;
use mod_api::{DrawContext, Identifier, Text};
use std::sync::Arc;

/// What makes the "recipes": the player trades with a villager for emeralds.
const STATIONS: [&str; 2] = ["minecraft:emerald", "minecraft:villager_spawn_egg"];

pub struct Professions;
struct Page;

fn id(path: &str) -> Identifier {
    Identifier::parse(&format!("justenoughprofessions:{path}")).expect("a name")
}
fn kind() -> RecipeType<Entry> {
    RecipeType::new(id("professions"))
}

impl Plugin for Professions {
    fn uid(&self) -> Identifier {
        id("jei_plugin")
    }
    fn register_categories(&self, _: &Context, categories: &mut Categories) {
        categories.add(Page);
    }
    fn register_crafting_stations(&self, cx: &Context, stations: &mut Stations) {
        for item in STATIONS.iter().filter_map(|item| cx.host.item_key(&Identifier::parse(item).ok()?)) {
            stations.add(&[kind().uid()], TypedIngredient::from(item));
        }
    }
    fn register_recipes(&self, cx: &Context, recipes: &mut RecipeRegistration) {
        recipes.add(cx, &kind(), jobs::entries(cx.host));
    }
}

impl RecipeCategory for Page {
    type Recipe = Entry;
    fn recipe_type(&self) -> RecipeType<Entry> {
        kind()
    }
    fn title(&self) -> Text {
        Text::translate("justenoughprofessions.professions.title", vec![])
    }
    fn width(&self) -> i32 {
        72
    }
    fn height(&self) -> i32 {
        62
    }
    fn icon(&self) -> Option<Picture> {
        Some(Arc::new(Texture::new(id("textures/gui/profession_icon.png"), 0, 0, 16, 16)))
    }
    fn set_recipe(&self, _: &Context, builder: &mut LayoutBuilder, entry: &Entry, _: &FocusGroup) {
        builder.output(56, 23).add_all(entry.blocks.iter().copied()).standard_background();
    }
    fn draw(&self, cx: &Context, draw: &mut dyn DrawContext, entry: &Entry, _: &[RecipeSlot], mouse: [f64; 2]) {
        villager::draw(draw, &entry.job, mouse);
        words::draw(cx.host, draw, &entry.job);
    }
}
