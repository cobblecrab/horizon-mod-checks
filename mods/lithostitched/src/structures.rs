//! Hands the structures that are put together from pieces over to this mod's own layout, and takes those that carry a
//! condition out of their wrapping.
use serde_json::{Value, json};

use crate::jigsaw::{Config, PART, part_name};
use crate::json::{Read, field, full};
use crate::land::Maker;
use crate::placement::Condition;
use crate::processors::is_ours;
use crate::world::World;

/// A structure whose pieces this mod lays out.
pub const JIGSAW: &str = "lithostitched:internal/jigsaw";
/// Another one with a condition.
pub const OTHER: &str = "lithostitched:internal/other";

/// What this mod adds to a structure, next to the rest of its file.
pub const CONDITIONS: &str = "conditions";

/// Features that are written out inside a pool get a name, because the game's own pieces only know names.
pub fn name_features(world: &mut World) {
    let mut found = Vec::new();
    for (kind, inside) in [("template_pools", "feature"), ("structures", "element_type")] {
        for id in world.registry(kind).ids() {
            if !world.registry(kind).mentions(&id, "feature") || !world.registry(kind).mentions(&id, inside) {
                continue;
            }
            let Some(mut value) = world.get(kind, &id).cloned() else { continue };
            let before = found.len();
            elements(&mut value, &mut |element| {
                if !matches!(element.get("feature"), Some(Value::Object(_))) {
                    return;
                }
                let name = part_name(&element["feature"]).replace("piece/", "pool_feature/");
                found.push((name.clone(), std::mem::replace(&mut element["feature"], Value::String(name))));
            });
            if found.len() > before {
                world.registry(kind).set(&id, value);
            }
        }
    }
    for (name, feature) in found {
        world.registry("placed_features").set(&name, feature);
    }
}

/// Every piece in a pool or a structure, also those inside others.
fn elements(value: &mut Value, act: &mut dyn FnMut(&mut Value)) {
    match value {
        Value::Object(fields) => {
            fields.values_mut().for_each(|inside| elements(inside, act));
            if value.get("element_type").is_some() {
                act(value);
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|inside| elements(inside, act)),
        _ => {}
    }
}

/// The features by which this mod puts down buildings with block changers of its own.
fn add_parts(world: &mut World) {
    let mut found = Vec::new();
    for kind in ["template_pools", "structures"] {
        for id in world.registry(kind).ids() {
            if !world.registry(kind).mentions(&id, "element_type") {
                continue;
            }
            let Some(mut value) = world.get(kind, &id).cloned() else { continue };
            elements(&mut value, &mut |element| {
                if element.get("processors").is_some_and(|list| is_ours(world, list)) {
                    found.push((part_name(element), element.clone()));
                }
            });
        }
    }
    for (name, element) in found {
        let feature = json!({"type": PART, "world": world.key, "element": element});
        world.registry("placed_features").set(&name, json!({"feature": feature, "placement": []}));
    }
}

pub fn compile_all(world: &mut World, maker: &dyn Maker) {
    add_parts(world);
    for id in world.registry("structures").ids() {
        let Some(value) = world.get("structures", &id).cloned() else { continue };
        match structure(world, maker, &id, &value) {
            Ok(new) if new == value => {}
            Ok(new) => world.registry("structures").set(&id, new),
            Err(error) => world.note(format!("Structure {id}: {error}")),
        }
    }
}

fn structure(world: &mut World, maker: &dyn Maker, id: &str, value: &Value) -> Read<Value> {
    let mut conditions = Vec::new();
    let mut plain = value.clone();
    let mut deep = 0;
    while plain["type"].as_str().map(full).as_deref() == Some("lithostitched:delegating") {
        deep += 1;
        if deep > 16 {
            return Err("It stands for itself".into());
        }
        if let Some(condition) = plain.get("spawn_condition") {
            Condition::read(maker, condition)?;
            conditions.push(condition.clone());
        }
        plain = match field(&plain, "delegate")? {
            Value::String(name) => {
                let name = full(name);
                world.get("structures", &name).cloned().ok_or_else(|| format!("Unknown structure {name}"))?
            }
            inside => inside.clone(),
        };
        // Its insides may have been handed over already: a structure can stand for another one.
        if let Some(more) = plain.get(CONDITIONS).and_then(Value::as_array) {
            conditions.extend(more.iter().cloned());
        }
    }
    let kind = plain["type"].as_str().map(full).unwrap_or_default();
    let vanilla = match kind.as_str() {
        "minecraft:jigsaw" => Some(true),
        "lithostitched:jigsaw" => Some(false),
        JIGSAW => plain["vanilla"].as_bool(),
        _ => None,
    };
    if let Some(vanilla) = vanilla {
        aliases(world, &mut plain["pool_aliases"])?;
        if plain["pool_aliases"].is_null() {
            plain.as_object_mut().ok_or("Not a structure")?.remove("pool_aliases");
        }
        Config::read(maker, &plain, vanilla, world.breaks_parity)?;
        plain["type"] = json!(JIGSAW);
        plain["vanilla"] = json!(vanilla);
    } else if !conditions.is_empty() || changes(world, &kind, &plain) {
        if kind == OTHER {
            plain = plain["delegate"].take();
        }
        let mut wrapped = json!({"type": OTHER, "changes": changes(world, &full(plain["type"].as_str().unwrap_or_default()), &plain)});
        for key in ["biomes", "step", "terrain_adaptation", "spawn_overrides"] {
            if let Some(setting) = plain.get(key) {
                wrapped[key] = setting.clone();
            }
        }
        wrapped["delegate"] = plain;
        plain = wrapped;
    } else {
        return Ok(plain);
    }
    if !conditions.is_empty() {
        plain[CONDITIONS] = Value::Array(conditions);
    }
    plain["world"] = json!(world.key);
    plain["id"] = json!(id);
    Ok(plain)
}

/// This mod's list for the blocks in the files of a kind of structure.
pub fn templates_list(kind: &str, warm: bool) -> Option<&'static str> {
    Some(match kind.strip_prefix("minecraft:")? {
        "end_city" => "end_city",
        "igloo" => "igloo",
        "nether_fossil" => "nether_fossil",
        "ocean_ruin" if warm => "ocean_ruin_warm",
        "ocean_ruin" => "ocean_ruin_cold",
        "ruined_portal" => "ruined_portal",
        "shipwreck" => "shipwreck",
        "woodland_mansion" => "woodland_mansion",
        _ => return None,
    })
}

/// The one for the blocks that code puts down.
pub fn blocks_list(kind: &str) -> Option<&'static str> {
    Some(match kind.strip_prefix("minecraft:")? {
        "buried_treasure" => "buried_treasure",
        "mineshaft" => "mineshaft",
        "fortress" => "nether_fortress",
        "ocean_monument" => "ocean_monument",
        "desert_pyramid" => "desert_temple",
        "jungle_temple" => "jungle_temple",
        "swamp_hut" => "swamp_hut",
        "stronghold" => "stronghold",
        "ruined_portal" => "ruined_portal",
        "nether_fossil" => "nether_fossil",
        _ => return None,
    })
}

/// Whether a structure of the game's own kinds has something of this mod in it, apart from conditions.
fn changes(world: &World, kind: &str, structure: &Value) -> bool {
    let registry = |name: &str, id: &str| world.registries.get(name).and_then(|all| all.read_only(&format!("lithostitched:{id}")));
    let filled = |list: Option<&str>| {
        let list = list.and_then(|list| registry("processor_lists", list));
        list.is_some_and(|list| list.get("processors").unwrap_or(&list).as_array().is_some_and(|all| !all.is_empty()))
    };
    let picks = |list: &str, known: &dyn Fn(usize) -> String, count: usize| {
        let list = registry("lithostitched/template_list", list);
        let list = list.as_ref().and_then(Value::as_array);
        list.is_none_or(|all| all.len() != count || all.iter().enumerate().any(|(n, one)| one.as_str().map(full) != Some(known(n))))
    };
    let warm = structure["biome_temp"] == "warm";
    if filled(blocks_list(kind)) || world.breaks_parity && filled(templates_list(kind, warm)) {
        return true;
    }
    match kind {
        // The original draws once more for a portal, and in a mansion's secret rooms.
        "minecraft:ruined_portal" => {
            world.breaks_parity || !world.tag("block", "lithostitched:supports_ruined_portal_leaves").is_empty()
        }
        "minecraft:woodland_mansion" => world.breaks_parity || filled(Some("desert_temple")),
        "minecraft:shipwreck" => world.breaks_parity,
        "minecraft:nether_fossil" => {
            world.breaks_parity && picks("nether_fossil", &|n| format!("minecraft:nether_fossils/fossil_{}", n + 1), 14)
        }
        "minecraft:mineshaft" => !world.tag("block", "lithostitched:supports_mineshaft_extension").is_empty(),
        _ => false,
    }
}

/// Writes out the sets of pools in `internal/random_entries`.
fn aliases(world: &World, list: &mut Value) -> Read<()> {
    for alias in list.as_array_mut().into_iter().flatten() {
        if alias["type"].as_str().map(full).as_deref() == Some("lithostitched:internal/random_entries") {
            for pools in alias["pools"].as_array_mut().into_iter().flatten() {
                *pools = json!(world.holders("worldgen/template_pool", pools)?);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::tests::Simple;
    use crate::world::tests::world;

    #[test]
    fn a_wrapped_village_becomes_one_of_ours() {
        let village = json!({
            "type": "minecraft:jigsaw", "biomes": "#a:b", "step": "surface_structures", "start_pool": "a:start", "size": 6,
            "start_height": {"absolute": 0}, "use_expansion_hack": true, "max_distance_from_center": 80,
        });
        let grid = json!({"type": "lithostitched:true"});
        let mut world = world(&[
            ("structures", "a:village", village.clone()),
            ("structures", "a:twice", json!({"type": "lithostitched:delegating", "delegate": "a:wrapped", "spawn_condition": grid})),
            ("structures", "a:wrapped", json!({"type": "lithostitched:delegating", "delegate": village, "spawn_condition": grid, "attributes": {"a": 1}})),
            ("structures", "a:hut", json!({"type": "minecraft:swamp_hut", "biomes": "a:swamp"})),
            ("structures", "a:rare", json!({"type": "lithostitched:delegating", "delegate": "a:hut", "spawn_condition": grid})),
        ]);
        compile_all(&mut world, &Simple);
        let mut get = |id: &str| world.get("structures", id).unwrap().clone();
        assert_eq!((&get("a:village")["type"], get("a:village").get(CONDITIONS)), (&json!(JIGSAW), None));
        assert_eq!(get("a:wrapped")[CONDITIONS], json!([grid]));
        assert_eq!(get("a:twice")[CONDITIONS], json!([grid, grid]));
        assert_eq!((&get("a:twice")["id"], &get("a:twice")["size"]), (&json!("a:twice"), &json!(6)));
        assert_eq!(get("a:hut")["type"], "minecraft:swamp_hut");
        assert_eq!((&get("a:rare")["type"], &get("a:rare")["delegate"]["type"]), (&json!(OTHER), &json!("minecraft:swamp_hut")));
        assert!(world.notes.is_empty(), "{:?}", world.notes);
    }
}
