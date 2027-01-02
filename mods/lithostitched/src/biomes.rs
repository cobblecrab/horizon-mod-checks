//! The modifiers for biomes. The game does these after every other mod's changes to biomes, in three rounds: what adds,
//! what takes away, what replaces. In a round the priority says nothing: the original hands them over in Java's order.
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::json::{Read, bool_or_else, field, float, full, id, int, one_or_more, text};
use crate::modifiers::{Modifier, attributes, by_priority, list_of, set_attributes};
use crate::target;
use crate::world::World;

const STEPS: [&str; 11] = [
    "raw_generation",
    "lakes",
    "local_modifications",
    "underground_structures",
    "surface_structures",
    "strongholds",
    "underground_ores",
    "underground_decoration",
    "fluid_springs",
    "vegetal_decoration",
    "top_layer_modification",
];
const SPAWNS: &str = "minecraft:gameplay/natural_mob_spawns";

#[derive(Clone, Debug, PartialEq)]
enum What {
    AddSpawns(Vec<(String, Value)>),
    AddFeatures(usize, Vec<String>),
    AddCosts(Map<String, Value>),
    RemoveFeatures(usize, Vec<String>),
    RemoveSpawns(Vec<String>),
    Climate(Map<String, Value>),
    Effects { effects: Map<String, Value>, attributes: Map<String, Value> },
    /// These two come before the other mods' changes. `EARLY` says when they are read here.
    Attributes { attributes: Map<String, Value>, append: bool },
    Timeline { timeline: String, append: bool },
}

/// `modifiers::apply` does these for the generator. What a biome looks like is asked before there is one, so then they are
/// changes like the others.
const EARLY: [&str; 2] = ["set_biome_attributes", "set_biome_timeline"];
/// The timelines that count in a biome only.
pub const TIMELINES: &str = "lithostitched:timelines";

/// One change, and the biomes it's for.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub biomes: BTreeSet<String>,
    what: What,
}

impl Change {
    fn round(&self) -> u8 {
        match self.what {
            What::Attributes { .. } | What::Timeline { .. } => 0,
            What::AddSpawns(_) | What::AddFeatures(..) | What::AddCosts(_) => 1,
            What::RemoveFeatures(..) | What::RemoveSpawns(_) => 2,
            What::Climate(_) | What::Effects { .. } => 3,
        }
    }
}

/// The changes to make, in their order. `world` holds the biomes as they are before any mod's changes, and `categories`
/// says for each creature what kind of creature it is.
pub fn changes(world: &mut World, modifiers: &[Modifier], categories: &BTreeMap<String, String>) -> Vec<Change> {
    let late: Vec<Modifier> = modifiers.iter().filter(|modifier| !early(modifier)).cloned().collect();
    read_all(world, &late, categories)
}

fn early(modifier: &Modifier) -> bool {
    EARLY.contains(&modifier.kind.as_str())
}

/// The same with the early ones, for what the player sees and what lives there.
pub fn all_changes(world: &mut World, modifiers: &[Modifier], categories: &BTreeMap<String, String>) -> Vec<Change> {
    let mut sorted = by_priority(modifiers);
    sorted.retain(early);
    sorted.extend(modifiers.iter().filter(|modifier| !early(modifier)).cloned());
    read_all(world, &sorted, categories)
}

fn read_all(world: &mut World, modifiers: &[Modifier], categories: &BTreeMap<String, String>) -> Vec<Change> {
    let mut changes = Vec::new();
    for modifier in modifiers {
        match read(world, modifier, categories) {
            Ok(Some(change)) => changes.push(change),
            Ok(None) => {}
            Err(error) => world.note(format!("Couldn't apply modifier {}: {error}", modifier.id)),
        }
    }
    changes.sort_by_key(Change::round);
    changes
}

fn read(world: &mut World, modifier: &Modifier, categories: &BTreeMap<String, String>) -> Read<Option<Change>> {
    let file = &modifier.file;
    let what = match modifier.kind.as_str() {
        "add_biome_spawns" => {
            let mut spawners = Vec::new();
            for spawner in one_or_more(field(file, "spawners")?) {
                spawners.push(self::spawner(&spawner, categories)?);
            }
            What::AddSpawns(spawners)
        }
        "add_features" => What::AddFeatures(step(file)?, features(world, file)?),
        "remove_features" => What::RemoveFeatures(step(file)?, features(world, file)?),
        "add_spawn_costs" => {
            let costs = field(file, "spawn_costs")?.as_object().ok_or("spawn_costs: not a map")?;
            let mut read = Map::new();
            for (creature, cost) in costs {
                let part = |key: &str| field(cost, key).and_then(float);
                read.insert(full(creature), json!({"energy_budget": part("energy_budget")?, "charge": part("charge")?}));
            }
            What::AddCosts(read)
        }
        "remove_biome_spawns" => What::RemoveSpawns(world.holders("entity_type", field(file, "mobs")?)?),
        "replace_climate" => What::Climate(climate(field(file, "climate")?)?),
        "replace_effects" => effects(field(file, "effects")?)?,
        "set_biome_attributes" => {
            What::Attributes { attributes: attributes(field(file, "attributes")?)?, append: bool_or_else(file, "append", true) }
        }
        "set_biome_timeline" => What::Timeline { timeline: id(file, "timeline")?, append: bool_or_else(file, "append", true) },
        _ => return Ok(None),
    };
    let biomes = target::ids(world, "biomes", "worldgen/biome", field(file, "biomes")?)?;
    Ok(Some(Change { biomes: biomes.into_iter().collect(), what }))
}

fn step(file: &Value) -> Read<usize> {
    let name = text(file, "step")?;
    STEPS.iter().position(|step| *step == name).ok_or_else(|| format!("Unknown step {name}"))
}

fn features(world: &mut World, file: &Value) -> Read<Vec<String>> {
    let features = world.holders("worldgen/placed_feature", field(file, "features")?)?;
    match features.iter().find(|id| !world.registry("placed_features").has(id)) {
        Some(gone) => Err(format!("Unknown placed feature {gone}")),
        None => Ok(features),
    }
}

/// The kind of creature, and the entry as 26.4.1 writes it.
fn spawner(value: &Value, categories: &BTreeMap<String, String>) -> Read<(String, Value)> {
    let creature = id(value, "type")?;
    let category = categories.get(&creature).ok_or_else(|| format!("Unknown entity type {creature}"))?;
    // The game puts a pig where something stands that isn't a creature.
    let (creature, category) = if category == "misc" {
        ("minecraft:pig".to_owned(), "creature".to_owned())
    } else {
        (creature, category.clone())
    };
    let weight = int(field(value, "weight")?)?;
    // 26.4.1 has one `count` where 26.1.2 had the least and the most.
    if let (Some(count), None, None) = (value.get("count"), value.get("minCount"), value.get("maxCount")) {
        if weight < 0 {
            return Err(format!("Weight must be positive: {weight}"));
        }
        return Ok((category, json!({"type": creature, "count": count, "weight": weight})));
    }
    let (least, most) = (int(field(value, "minCount")?)?, int(field(value, "maxCount")?)?);
    if weight < 0 {
        return Err(format!("Weight must be positive: {weight}"));
    }
    if least < 1 || most < 1 {
        return Err("Value must be positive".into());
    }
    if least > most {
        return Err("minCount needs to be smaller or equal to maxCount".into());
    }
    let count = if least == most {
        json!(least)
    } else {
        json!({"type": "minecraft:uniform", "min_inclusive": least, "max_inclusive": most})
    };
    Ok((category, json!({"type": creature, "count": count, "weight": weight})))
}

fn climate(value: &Value) -> Read<Map<String, Value>> {
    let mut read = Map::new();
    if let Some(rain) = value.get("has_precipitation") {
        rain.as_bool().ok_or("has_precipitation: not a boolean")?;
        read.insert("has_precipitation".into(), rain.clone());
    }
    for key in ["temperature", "downfall"] {
        if let Some(number) = value.get(key) {
            float(number)?;
            read.insert(key.into(), number.clone());
        }
    }
    if let Some(modifier) = value.get("temperature_modifier") {
        if !matches!(modifier.as_str(), Some("none" | "frozen")) {
            return Err("temperature_modifier: not none or frozen".into());
        }
        read.insert("temperature_modifier".into(), modifier.clone());
    }
    Ok(read)
}

fn effects(value: &Value) -> Read<What> {
    let colour = |key: &str| -> Read<Option<Value>> {
        let Some(colour) = value.get(key) else { return Ok(None) };
        Ok(Some(Value::String(format!("#{:06x}", int(colour)? & 0xff_ffff))))
    };
    let mut effects = Map::new();
    for key in ["water_color", "foliage_color", "dry_foliage_color", "grass_color"] {
        if let Some(colour) = colour(key)? {
            effects.insert(key.into(), colour);
        }
    }
    if let Some(modifier) = value.get("grass_color_modifier") {
        if !matches!(modifier.as_str(), Some("none" | "dark_forest" | "swamp")) {
            return Err(format!("Unknown grass_color_modifier {modifier}"));
        }
        effects.insert("grass_color_modifier".into(), modifier.clone());
    }
    let mut attributes = Map::new();
    for key in ["fog_color", "water_fog_color", "sky_color"] {
        if let Some(colour) = colour(key)? {
            attributes.insert(format!("minecraft:visual/{key}"), colour);
        }
    }
    // These three are always replaced, by nothing where the file says nothing.
    let particles = value.get("particle").map(|particle| vec![particle.clone()]).unwrap_or_default();
    attributes.insert("minecraft:visual/ambient_particles".into(), particles.into());
    let mut sounds = Map::new();
    for (from, to) in [("ambient_sound", "loop"), ("mood_sound", "mood"), ("additions_sound", "additions")] {
        if let Some(sound) = value.get(from) {
            sounds.insert(to.into(), sound.clone());
        }
    }
    attributes.insert("minecraft:audio/ambient_sounds".into(), sounds.into());
    let music = value.get("music").map_or_else(|| json!({}), |music| json!({"default": music}));
    attributes.insert("minecraft:audio/background_music".into(), music);
    if let Some(volume) = value.get("music_volume") {
        if !(0.0..=1.0).contains(&float(volume)?) {
            return Err(format!("music_volume: {volume} outside of range [0.0:1.0]"));
        }
        attributes.insert("minecraft:audio/music_volume".into(), volume.clone());
    }
    Ok(What::Effects { effects, attributes })
}

/// The object under `key`, made when it isn't there.
fn part<'a>(value: &'a mut Value, key: &str) -> &'a mut Map<String, Value> {
    if !value[key].is_object() {
        value[key] = json!({});
    }
    value[key].as_object_mut().expect("just made")
}

/// The part of a biome that says which creatures appear.
fn spawns(biome: &mut Value) -> &mut Value {
    let entry = part(biome, "attributes")
        .entry(SPAWNS)
        .or_insert_with(|| json!({"argument": {"spawn_costs": {}, "spawns_by_category": {}}, "modifier": "overlay"}));
    if entry.get("argument").is_some() { &mut entry["argument"] } else { entry }
}

/// Makes the changes that are for this biome.
pub fn apply(changes: &[Change], id: &str, biome: &mut Value) {
    for change in changes.iter().filter(|change| change.biomes.contains(id)) {
        match &change.what {
            What::AddSpawns(spawners) => {
                let all = spawns(biome);
                part(all, "spawns_by_category");
                for (category, spawner) in spawners {
                    list_of(&mut all["spawns_by_category"], category).push(spawner.clone());
                }
            }
            What::RemoveSpawns(creatures) => {
                for list in part(spawns(biome), "spawns_by_category").values_mut().filter_map(Value::as_array_mut) {
                    list.retain(|entry| !entry["type"].as_str().is_some_and(|name| creatures.contains(&full(name))));
                }
            }
            What::AddCosts(costs) => {
                let all = part(spawns(biome), "spawn_costs");
                all.retain(|creature, _| !costs.contains_key(&full(creature)));
                all.extend(costs.clone());
            }
            What::AddFeatures(step, features) => {
                let steps = list_of(biome, "features");
                while steps.len() <= *step {
                    steps.push(json!([]));
                }
                let list = plain(&mut steps[*step]);
                for feature in features {
                    // One that is there already would run once in Java too.
                    if !list.iter().any(|other| other.as_str().map(full).as_ref() == Some(feature)) {
                        list.push(Value::String(feature.clone()));
                    }
                }
            }
            What::RemoveFeatures(step, features) => {
                if let Some(list) = list_of(biome, "features").get_mut(*step) {
                    plain(list).retain(|one| !one.as_str().is_some_and(|name| features.contains(&full(name))));
                }
            }
            What::Attributes { attributes, append } => set_attributes(biome, attributes, *append),
            What::Timeline { timeline, append } => {
                // One name may stand there instead of a list.
                let list = plain(&mut biome[TIMELINES]);
                if !append {
                    list.clear();
                }
                list.push(Value::String(timeline.clone()));
            }
            What::Climate(climate) => {
                if let Some(biome) = biome.as_object_mut() {
                    biome.extend(climate.clone());
                }
            }
            What::Effects { effects, attributes } => {
                part(biome, "effects").extend(effects.clone());
                part(biome, "attributes").extend(attributes.clone());
            }
        }
    }
}

/// A step may be one name instead of a list.
fn plain(step: &mut Value) -> &mut Vec<Value> {
    if !step.is_array() {
        *step = Value::Array(if step.is_null() { Vec::new() } else { vec![step.take()] });
    }
    step.as_array_mut().expect("just made")
}

/// Which clothes the villagers of a biome wear, by this mod's tags: `VillagerTypeMixin`. The game has a list for it that data
/// packs can change, so each of the tags says it there, after everything else. `files` are those of the data packs.
pub fn clothes(files: &mut Vec<(String, Vec<Vec<u8>>)>) {
    const LIST: &str = "data_maps/neoforge:worldgen/biome/villager_types";
    let mut kinds: Vec<String> = files.iter().filter_map(|(path, _)| crate::json::villager_kind(path.strip_prefix("tags/")?)).collect();
    // In Java the first type whose tag has the biome counts, here the last one.
    kinds.sort_unstable_by(|a, b| b.cmp(a));
    let said = kinds.iter().map(|kind| {
        let tag = format!("#{}", crate::json::villager_tag(kind));
        serde_json::to_vec(&json!({"values": {tag: {"villager_type": kind}}})).expect("json")
    });
    match files.iter_mut().find(|(path, _)| path == LIST) {
        Some((_, list)) => list.extend(said),
        None => files.push((LIST.into(), said.collect())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::listed;
    use crate::world::tests::world;

    #[test]
    fn villagers_wear_what_the_tags_say() {
        let tag = |name: &str| (format!("tags/{name}"), vec![b"{}".to_vec()]);
        let list = "data_maps/neoforge:worldgen/biome/villager_types";
        let mut files = vec![
            tag("lithostitched:worldgen/biome/has_villager_type/desert"),
            tag("lithostitched:worldgen/biome/has_villager_type/snow"),
            tag("a:worldgen/biome/has_villager_type/b"),
            tag("minecraft:worldgen/biome/has_villager_type/taiga"),
            tag("a:worldgen/biome/is_b"),
            (list.to_string(), vec![b"first".to_vec()]),
        ];
        clothes(&mut files);
        let said: Vec<Value> = files[5].1[1..].iter().map(|bytes| serde_json::from_slice(bytes).unwrap()).collect();
        assert_eq!(files.len(), 6);
        assert_eq!(said, [
            json!({"values": {"#lithostitched:has_villager_type/snow": {"villager_type": "minecraft:snow"}}}),
            json!({"values": {"#lithostitched:has_villager_type/desert": {"villager_type": "minecraft:desert"}}}),
            json!({"values": {"#a:has_villager_type/b": {"villager_type": "a:b"}}}),
        ]);
    }

    fn run(files: &[Value]) -> Value {
        let mut world = world(&[
            ("biomes", "a:hot", json!({"temperature": 2.0, "downfall": 0.0, "has_precipitation": false})),
            ("biomes", "a:cold", json!({"temperature": 0.0, "downfall": 0.5, "has_precipitation": true})),
            ("placed_features", "a:tree", json!({})),
            ("placed_features", "a:rock", json!({})),
        ]);
        world.add_tag("entity_type", "a:rare", json!({"values": ["ghast", "a:wisp"]}));
        let categories = [("minecraft:ghast", "monster"), ("minecraft:pig", "creature"), ("minecraft:arrow", "misc")];
        let categories = categories.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let files = files.iter().enumerate().map(|(n, file)| (format!("a:{n}"), file.clone())).collect();
        let modifiers = listed(&mut world, files, Vec::new());
        let changes = changes(&mut world, &modifiers, &categories);
        assert!(world.notes.is_empty(), "{:?}", world.notes);
        let mut biome = json!({"temperature": 1.0, "features": [["a:rock"], "a:rock"], "effects": {"water_color": "#000001"},
            "attributes": {SPAWNS: {"modifier": "overlay", "argument": {"spawn_costs": {}, "spawns_by_category": {"monster": [{"type": "ghast", "count": 1, "weight": 1}]}}}}});
        super::apply(&changes, "a:hot", &mut biome);
        let mut other = json!({});
        super::apply(&changes, "a:nowhere", &mut other);
        assert_eq!(other, json!({}));
        biome
    }

    #[test]
    fn features_come_and_go() {
        let biome = run(&[
            json!({"type": "lithostitched:remove_features", "biomes": "a:hot", "features": ["a:rock"], "step": "lakes", "priority": 0}),
            json!({"type": "lithostitched:add_features", "biomes": {"type": "lithostitched:any"}, "features": "a:tree", "step": "local_modifications"}),
            // Taking away comes after adding, whatever the priority.
            json!({"type": "lithostitched:add_features", "biomes": "a:hot", "features": ["a:rock", "a:tree"], "step": "lakes"}),
        ]);
        assert_eq!(biome["features"], json!([["a:rock"], ["a:tree"], ["a:tree"]]));
    }

    #[test]
    fn creatures() {
        let add = json!({"type": "lithostitched:add_biome_spawns", "biomes": ["a:hot"], "spawners": [
            {"type": "ghast", "weight": 3, "minCount": 1, "maxCount": 2}, {"type": "arrow", "weight": 4, "minCount": 2, "maxCount": 2}]});
        let costs = json!({"type": "lithostitched:add_spawn_costs", "biomes": "a:hot", "spawn_costs": {"ghast": {"charge": 1, "energy_budget": 0.5}}});
        let biome = run(&[add.clone(), costs.clone()]);
        let there = &biome["attributes"][SPAWNS]["argument"];
        assert_eq!(there["spawns_by_category"]["monster"][1], json!({"type": "minecraft:ghast", "weight": 3, "count": {"type": "minecraft:uniform", "min_inclusive": 1, "max_inclusive": 2}}));
        assert_eq!(there["spawns_by_category"]["creature"], json!([{"type": "minecraft:pig", "weight": 4, "count": 2}]));
        assert_eq!(there["spawn_costs"], json!({"minecraft:ghast": {"charge": 1.0, "energy_budget": 0.5}}));
        let biome = run(&[add, json!({"type": "lithostitched:remove_biome_spawns", "biomes": "a:hot", "mobs": "#a:rare"})]);
        assert_eq!(biome["attributes"][SPAWNS]["argument"]["spawns_by_category"]["monster"], json!([]));
    }

    #[test]
    fn weather_and_looks() {
        let hot = json!({"type": "lithostitched:biome/climate", "temperature": {"min_inclusive": 1.5}});
        let biome = run(&[
            json!({"type": "lithostitched:replace_climate", "biomes": hot, "climate": {"temperature": 0.25, "has_precipitation": true}}),
            json!({"type": "lithostitched:replace_effects", "biomes": hot, "effects": {"sky_color": 255, "grass_color": 65280, "grass_color_modifier": "swamp"}}),
        ]);
        assert_eq!((&biome["temperature"], &biome["has_precipitation"]), (&json!(0.25), &json!(true)));
        assert_eq!(biome["effects"], json!({"water_color": "#000001", "grass_color": "#00ff00", "grass_color_modifier": "swamp"}));
        assert_eq!(biome["attributes"]["minecraft:visual/sky_color"], "#0000ff");
        // The original forgets the sounds, the music and the particles when the file doesn't name them.
        assert_eq!(biome["attributes"]["minecraft:audio/background_music"], json!({}));
        assert_eq!(biome["attributes"]["minecraft:visual/ambient_particles"], json!([]));
    }
}
