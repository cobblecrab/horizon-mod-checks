//! What other mods do with guides by code: a guide of their own, tags of their own in its pages, and opening it.
//! `Guide.builder`, `TagCompiler` and `GuidesCommon.openGuide`.
//!
//! ```ignore
//! // In the mod's `register`:
//! guideme::api::add_guide("mymod:book");
//! guideme::api::add_item_text("mymod:Weight", |item| Text::literal(weight_of(item)));
//! ```
use crate::guides::Guide;
use mod_api::{ClientHost, Text};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

/// What a tag shows about the item in its `id`, such as `minecraft:stone`.
pub type ItemText = dyn Fn(&str) -> Text + Send + Sync;

static GUIDES: RwLock<Vec<Arc<str>>> = RwLock::new(Vec::new());
static TAGS: RwLock<BTreeMap<&'static str, Arc<ItemText>>> = RwLock::new(BTreeMap::new());
static ASKED: Mutex<Option<String>> = Mutex::new(None);

/// `Guide.builder(id).build()`. Its pages lie in `assets/<mod>/guides/<mod>/<name>/`. A guide with this name in the files goes before it.
pub fn add_guide(id: &str) {
    let mut guides = GUIDES.write().unwrap_or_else(PoisonError::into_inner);
    if !guides.iter().any(|known| **known == *id) {
        guides.push(id.into());
    }
}

/// A tag in a line of text, `<mymod:Weight id="mymod:thing" />`, that says something about an item. As a `TagCompiler` whose
/// `compileFlowContext` asks for `MdxAttrs.getRequiredItem` and appends a text. The item must exist, or the page says that.
pub fn add_item_text(tag: &'static str, text: impl Fn(&str) -> Text + Send + Sync + 'static) {
    let mut tags = TAGS.write().unwrap_or_else(PoisonError::into_inner);
    tags.insert(tag, Arc::new(text));
}

/// `GuidesCommon.openGuide` for the player at this computer. A guide nobody has says so above the hotbar. Horizon only lets a mod open its
/// own screens, so this waits for GuideME's next turn: the next picture that is drawn.
pub fn open_guide(_: &dyn ClientHost, guide: &str) {
    *asked() = Some(guide.to_owned());
}

fn asked() -> MutexGuard<'static, Option<String>> {
    ASKED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The guide another mod wants open.
pub(crate) fn take_asked() -> Option<String> {
    asked().take()
}

/// The guides that were added.
pub(crate) fn guides() -> BTreeMap<Arc<str>, Guide> {
    let guides = GUIDES.read().unwrap_or_else(PoisonError::into_inner);
    guides
        .iter()
        .map(|id| (id.clone(), Guide::new(id)))
        .collect()
}

pub(crate) fn item_text(tag: &str) -> Option<Arc<ItemText>> {
    let tags = TAGS.read().unwrap_or_else(PoisonError::into_inner);
    tags.get(tag).cloned()
}
