//! What a page asks of the game while it is put together. The game itself answers in `crate::client`, the tests here
//! have a small made-up one.
use super::recipes::Recipe;
use crate::guides::Icon;
use crate::layout::rect::Size;
use crate::scene::world::{Being, World};
use mod_api::{BlockState, ItemStack, Text};
use std::sync::Arc;

/// An item with what the page says about its components.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// None is an empty stack: air is an item too.
    pub stack: Option<ItemStack>,
    /// Why the components can't be read. What stood before the mistake counts.
    pub wrong: Option<String>,
}

/// Why a block can't have a property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoProperty {
    Unknown,
    /// The property has no such value. With how Java writes the property.
    Value(String),
}

/// Why a structure can't stand in a scene, in the words of the original.
pub type Refused = String;

pub trait Game {
    fn is_item(&self, id: &str) -> bool;
    /// One of an item, `components` as in the command `/give`.
    fn item(&self, id: &str, components: Option<&str>) -> Found;
    /// The item in the list of pages.
    fn icon(&self, icon: &Icon) -> Option<ItemStack>;
    fn item_name(&self, stack: &ItemStack) -> Text;
    /// A text in the player's language.
    fn say(&self, text: &Text) -> String;
    /// The key for something, such as `key.jump`, as the player set it.
    fn key(&self, id: &str) -> Option<Text>;
    fn player(&self) -> String;
    fn has_mod(&self, id: &str) -> bool;

    fn recipe(&self, id: &str) -> Option<Arc<Recipe>>;
    /// All recipes that can make an item, sorted as the game sorts them.
    fn recipes_for(&self, item: &str) -> Vec<Arc<Recipe>>;
    /// `hideMissingRecipeErrors` in the settings.
    fn hides_missing_recipes(&self) -> bool;

    fn block(&self, id: &str) -> Option<BlockState>;
    fn with(
        &self,
        state: BlockState,
        property: &str,
        value: &str,
    ) -> Result<BlockState, NoProperty>;
    fn same_block(&self, a: BlockState, b: BlockState) -> bool;
    /// `setBlock`: also changes what stands beside it, such as a fence. None takes the block away.
    fn put(&self, world: &mut World, place: [i32; 3], state: Option<BlockState>);
    /// The file of a structure, `text` when it is written as one.
    fn structure(
        &self,
        world: &mut World,
        place: [i32; 3],
        file: &[u8],
        text: bool,
    ) -> Result<(), Refused>;
    /// The data of an entity, as in the command `/summon`. None when it is something else, such as only a number.
    fn data(&self, text: &str) -> Result<Option<mod_api::Compound>, String>;
    /// A living entity with its data, when there is such a kind.
    fn entity(&self, id: &str, data: mod_api::Compound) -> Option<mod_api::GuiEntity>;
    /// Where it stands in a scene of these blocks once a twentieth of a second went by, turned `yaw` and looking up or down
    /// by `pitch`. None when it's gone by then.
    fn stand(
        &self,
        world: &mut World,
        entity: mod_api::GuiEntity,
        place: [f32; 3],
        yaw: f32,
        pitch: f32,
    ) -> Option<Being>;

    /// How big a picture is, when its file can be read.
    fn picture_size(&self, file: &[u8]) -> Option<Size>;
}

/// The files beside the pages of a guide.
pub trait Files {
    fn file(&self, id: &str) -> Option<Vec<u8>>;
}
