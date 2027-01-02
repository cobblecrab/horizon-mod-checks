//! Everything this mod does to a world before the game reads it, in the original's order.
use std::collections::BTreeMap;

use serde_json::Value;

use crate::biomes::{self, Change};
use crate::injectors::{self, Dimension, Lists};
use crate::json::full;
use crate::land::Maker;
use crate::modifiers::{self, Modifier};
use crate::world::World;
use crate::{compile, density, structures, surface};

pub const MODIFIERS: &str = "lithostitched/worldgen_modifier";

/// What the pieces that run while land is made still need of a world.
const KEPT: [&str; 8] = [
    "processor_lists",
    "noises",
    "densities",
    "settings",
    "state_providers",
    "structures",
    "template_pools",
    "lithostitched/template_list",
];

#[derive(Default)]
pub struct Made {
    /// Collection, id and JSON of everything that is different now.
    pub changes: Vec<(String, String, String)>,
    /// What happens to the biomes after every other mod's changes to them.
    pub biomes: Vec<Change>,
    /// The dimensions whose biomes go through ours.
    pub dimensions: BTreeMap<String, Dimension>,
    /// Every dimension of the world, with the biomes that files of this mod's give it.
    pub stems: BTreeMap<String, Value>,
    /// The noise settings of each dimension that has any.
    pub settings: BTreeMap<String, String>,
    /// What a structure changes about the sky around who is in it, as JSON.
    pub attributes: BTreeMap<String, String>,
    /// What's left of the world.
    pub world: World,
    pub notes: Vec<String>,
}

fn listed(world: &mut World) -> Vec<Modifier> {
    let mut files = Vec::new();
    for id in world.registry(MODIFIERS).ids() {
        match world.get(MODIFIERS, &id).cloned() {
            Some(file) => files.push((id, file)),
            None => world.note(format!("Couldn't read modifier {id}")),
        }
    }
    let code = crate::api::modifiers(world);
    modifiers::listed(world, files, code)
}

/// Only what happens to the biomes.
pub fn biomes(mut world: World, categories: &BTreeMap<String, String>) -> Vec<Change> {
    let modifiers = listed(&mut world);
    biomes::all_changes(&mut world, &modifiers, categories)
}

/// The modifiers of what a dimension and the time of day do to the sky. They matter before there is any land.
pub const SKIES: [&str; 2] = ["set_dimension_attributes", "set_timeline_tracks"];

/// The timelines that count in one biome only, as JSON for the players: `timelines` by id, and for each of the `biomes` which.
pub fn biome_times(mut world: World, biomes: &BTreeMap<String, Value>) -> Value {
    let mut modifiers = listed(&mut world);
    modifiers.retain(|modifier| SKIES.contains(&modifier.kind.as_str()));
    modifiers::apply(&mut world, &modifiers, &[]);
    let (mut times, mut found) = (serde_json::Map::new(), serde_json::Map::new());
    for (biome, names) in biomes {
        // The original's game reads past a list that is wrong as well.
        let Ok(names) = world.holders("timeline", names) else { continue };
        let mut own = Vec::new();
        for name in names {
            let Some(time) = world.get("timelines", &name).cloned() else { continue };
            own.push(Value::String(name.clone()));
            times.insert(name, time);
        }
        found.insert(biome.clone(), own.into());
    }
    serde_json::json!({ "timelines": times, "biomes": found })
}

/// The dimension types and timelines that are different now: collection, id and JSON.
pub fn skies(mut world: World) -> Vec<(String, String, String)> {
    let mut modifiers = listed(&mut world);
    modifiers.retain(|modifier| SKIES.contains(&modifier.kind.as_str()));
    modifiers::apply(&mut world, &modifiers, &[]);
    let changes = world.changes().into_iter();
    changes.map(|(kind, id, text)| (kind.to_owned(), id.to_owned(), text)).collect()
}

/// `stems` are the world's dimensions, `categories` says what kind of creature each creature is, and `parents` gives the
/// biomes that a source of biomes without points can have.
pub fn make(
    mut world: World,
    stems: &BTreeMap<String, Value>,
    categories: &BTreeMap<String, String>,
    maker: &dyn Maker,
    lists: &dyn Lists,
    parents: impl Fn(&Value) -> Vec<String>,
) -> Made {
    let settings: BTreeMap<String, String> = stems
        .iter()
        .filter(|(_, stem)| stem["generator"]["type"].as_str().is_some_and(|kind| full(kind) == "minecraft:noise"))
        .filter_map(|(id, stem)| Some((id.clone(), full(stem["generator"]["settings"].as_str()?))))
        .collect();
    let stems: BTreeMap<String, Value> = stems
        .iter()
        .map(|(id, stem)| (id.clone(), injectors::settled(&mut world, stem).unwrap_or_else(|| stem.clone())))
        .collect();
    let modifiers = listed(&mut world);
    let biomes = biomes::changes(&mut world, &modifiers, categories);
    let pairs: Vec<(String, String)> = settings.clone().into_iter().collect();
    modifiers::apply(&mut world, &modifiers, &pairs);
    density::compile_all(&mut world);
    structures::name_features(&mut world);
    compile::compile_all(&mut world);
    let attributes = crate::atmosphere::of_structures(&world);
    structures::compile_all(&mut world, maker);
    surface::compile_all(&mut world, maker);
    surface::name_slopes(&mut world, settings.iter());
    surface::give_names(&mut world);
    let mut dimensions = BTreeMap::new();
    for (id, stem) in &stems {
        if let Some(mut dimension) = injectors::dimension(&mut world, lists, id, stem, &parents) {
            let legacy = settings
                .get(id)
                .and_then(|settings| world.get("settings", settings))
                .is_some_and(|settings| settings["legacy_random_source"].as_bool() == Some(true));
            for value in &mut dimension.injected.densities {
                match density::compile(&mut world, value, legacy) {
                    // One that has the only mix itself counts too.
                    Ok(new) => *value = crate::bounds::mistakes(&mut world, &new),
                    Err(error) => world.note(format!("Biomes of {id}: {error}")),
                }
            }
            dimensions.insert(id.clone(), dimension);
        }
    }
    let changes = world
        .changes()
        .into_iter()
        .filter(|(kind, ..)| !kind.starts_with("lithostitched/") && *kind != injectors::PRESETS)
        .map(|(kind, id, text)| (kind.to_owned(), id.to_owned(), text))
        .collect();
    let notes = std::mem::take(&mut world.notes);
    world.registries.retain(|kind, _| KEPT.contains(&kind.as_str()));
    Made { changes, biomes, dimensions, stems, settings, attributes, world, notes }
}
