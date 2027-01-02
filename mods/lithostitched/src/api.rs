//! For other mods, from their own code: list this mod under `[dependencies]` in `horizon-mod.toml`, and call these from
//! `Hooks::register`. What they add is written as in a data file, because that's how this mod reads everything.
//!
//! ```ignore
//! mod_lithostitched::api::add_worldgen_modifiers(|world, add| {
//!     let biomes = world.holders("worldgen/biome", &json!("#minecraft:is_forest")).unwrap_or_default();
//!     add("my_mod:more_trees", json!({"type": "lithostitched:add_features", "biomes": biomes, "features": "my_mod:tree",
//!         "step": "vegetal_decoration"}));
//! });
//! ```
use std::sync::{Arc, PoisonError, RwLock};

use serde_json::Value;

use crate::json::{Read, full};
use crate::world::World;

/// Takes an id and what a file with that id would say.
pub type Add<'a> = dyn FnMut(&str, Value) + 'a;
type Listener = dyn Fn(&World, &mut Add<'_>) + Send + Sync;
type Predicate = dyn Fn(&World, &Value) -> Read<bool> + Send + Sync;
type Modifier = dyn Fn(&mut World, &Value) -> Read<()> + Send + Sync;

#[derive(Default)]
struct Added {
    modifiers: Vec<Arc<Listener>>,
    injectors: Vec<Arc<Listener>>,
    regions: Vec<Arc<Listener>>,
    predicates: Vec<(String, Arc<Predicate>)>,
    kinds: Vec<(String, Arc<Modifier>)>,
}

static ADDED: RwLock<Added> = RwLock::new(Added {
    modifiers: Vec::new(),
    injectors: Vec::new(),
    regions: Vec::new(),
    predicates: Vec::new(),
    kinds: Vec::new(),
});

fn change(change: impl FnOnce(&mut Added)) {
    change(&mut ADDED.write().unwrap_or_else(PoisonError::into_inner));
}

/// `AddWorldgenModifiersEvent`: called each time a world reads its modifiers. A file with the same id wins.
pub fn add_worldgen_modifiers(listener: impl Fn(&World, &mut Add<'_>) + Send + Sync + 'static) {
    change(|added| added.modifiers.push(Arc::new(listener)));
}

/// `AddBiomeInjectorsEvent`: called for each dimension. A file with the same id for the same dimension wins.
pub fn add_biome_injectors(listener: impl Fn(&World, &mut Add<'_>) + Send + Sync + 'static) {
    change(|added| added.injectors.push(Arc::new(listener)));
}

/// `AddRegionsEvent`: called for each dimension in which some biome injector works. It wins from a file with the same id,
/// but not where a biome injector has that id: the original looks there.
pub fn add_regions(listener: impl Fn(&World, &mut Add<'_>) + Send + Sync + 'static) {
    change(|added| added.regions.push(Arc::new(listener)));
}

/// A load predicate of another mod: `test` gets what the file says under `predicate`.
pub fn add_load_predicate(kind: &str, test: impl Fn(&World, &Value) -> Read<bool> + Send + Sync + 'static) {
    change(|added| added.predicates.push((full(kind), Arc::new(test))));
}

/// A kind of modifier of another mod. It has a `priority` like the others, and `apply` gets its file.
pub fn add_modifier_kind(kind: &str, apply: impl Fn(&mut World, &Value) -> Read<()> + Send + Sync + 'static) {
    change(|added| added.kinds.push((full(kind), Arc::new(apply))));
}

fn ask(world: &World, listeners: impl Fn(&Added) -> &Vec<Arc<Listener>>) -> Vec<(String, Value)> {
    // Let go before they are called: one may add something itself.
    let listeners = listeners(&ADDED.read().unwrap_or_else(PoisonError::into_inner)).clone();
    let mut found = Vec::new();
    for listener in listeners {
        listener(world, &mut |id, file| found.push((full(id), file)));
    }
    found
}

pub(crate) fn modifiers(world: &World) -> Vec<(String, Value)> {
    ask(world, |added| &added.modifiers)
}

pub(crate) fn injectors(world: &World) -> Vec<(String, Value)> {
    ask(world, |added| &added.injectors)
}

pub(crate) fn regions(world: &World) -> Vec<(String, Value)> {
    ask(world, |added| &added.regions)
}

pub(crate) fn predicate(kind: &str) -> Option<Arc<Predicate>> {
    let added = ADDED.read().unwrap_or_else(PoisonError::into_inner);
    added.predicates.iter().find(|(name, _)| *name == full(kind)).map(|(_, test)| test.clone())
}

pub(crate) fn modifier_kind(kind: &str) -> Option<Arc<Modifier>> {
    let added = ADDED.read().unwrap_or_else(PoisonError::into_inner);
    added.kinds.iter().find(|(name, _)| *name == full(kind)).map(|(_, apply)| apply.clone())
}

/// Whether other mods add modifiers from code: only asking them says which.
pub fn has_modifiers() -> bool {
    !ADDED.read().unwrap_or_else(PoisonError::into_inner).modifiers.is_empty()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::modifiers::{apply, listed};
    use crate::world::tests::world;

    /// What is added here stays for the other tests, so everything has a name of its own and changes nothing of theirs.
    #[test]
    fn other_mods_add_their_own() {
        add_load_predicate("api_test:is", |_, predicate| Ok(predicate["yes"] == true));
        add_modifier_kind("api_test:rename", |world, file| {
            world.registry("api_test").set("a:a", file["to"].clone());
            Ok(())
        });
        let mut world = world(&[]);
        let file = |yes: bool, to: &str| json!({"type": "api_test:rename", "to": to, "predicate": {"type": "api_test:is", "yes": yes}});
        let files = vec![("a:one".to_owned(), file(true, "one")), ("a:two".to_owned(), file(false, "two"))];
        // The one from code runs last, and says nothing where there's a file with its id.
        let code = vec![
            ("a:one".to_owned(), json!({"type": "api_test:rename", "to": "no", "priority": 2000})),
            ("a:three".to_owned(), json!({"type": "api_test:rename", "to": "three", "priority": 3000})),
        ];
        let modifiers = listed(&mut world, files, code);
        assert_eq!(modifiers.len(), 2);
        apply(&mut world, &modifiers, &[]);
        assert_eq!(world.get("api_test", "a:a"), Some(&json!("three")));
        assert!(world.notes.is_empty(), "{:?}", world.notes);
    }
}
