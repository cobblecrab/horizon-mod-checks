//! What a modifier works on: entries by name, tag or list, all of them, or those that fit a description.
use serde_json::Value;

use crate::json::{Read, field, float, full, ours, range, text};
use crate::world::World;

/// The ids a target stands for, of the entries of `kind`, whose files lie in `folder`.
pub fn ids(world: &mut World, kind: &str, folder: &str, target: &Value) -> Read<Vec<String>> {
    let Some(name) = target.get("type").and_then(Value::as_str) else {
        return set(world, kind, folder, target);
    };
    match ours(name) {
        Some("any") => Ok(world.registry(kind).ids()),
        Some("holder_set") => set(world, kind, folder, field(target, "set")?),
        Some("regex") => {
            let pattern = crate::regex::Pattern::read(text(target, "pattern")?)?;
            let ids = world.registry(kind).ids();
            Ok(ids.into_iter().filter(|id| pattern.matches(id)).collect())
        }
        Some(which @ ("biome/climate" | "biome/has_feature")) if kind != "biomes" => {
            Err(format!("Cannot use \"{which}\" target type outside of biomes"))
        }
        Some("biome/climate") => climate(world, target),
        Some("biome/has_feature") => {
            let feature = full(text(target, "feature")?);
            let ids = world.registry(kind).ids();
            Ok(ids
                .into_iter()
                .filter(|id| {
                    let steps = world.registry(kind).get(id).map(|biome| biome["features"].clone());
                    let steps = steps.as_ref().and_then(Value::as_array).cloned().unwrap_or_default();
                    steps.iter().any(|step| {
                        world.holders("worldgen/placed_feature", step).is_ok_and(|ids| ids.contains(&feature))
                    })
                })
                .collect())
        }
        _ => Err(format!("Unknown target {name}")),
    }
}

fn set(world: &mut World, kind: &str, folder: &str, set: &Value) -> Read<Vec<String>> {
    let ids = world.holders(folder, set)?;
    match ids.iter().find(|id| !world.registry(kind).has(id)) {
        Some(gone) => Err(format!("Unbound entry {gone} in {folder}")),
        None => Ok(ids),
    }
}

fn climate(world: &mut World, target: &Value) -> Read<Vec<String>> {
    let side = |key: &str| target.get(key).map(range).transpose();
    let (temperature, downfall) = (side("temperature")?, side("downfall")?);
    let rain = target
        .get("has_precipitation")
        .map(|rain| rain.as_bool().ok_or("has_precipitation: not a boolean"))
        .transpose()?;
    let modifier = target
        .get("temperature_modifier")
        .map(|modifier| match modifier.as_str() {
            Some(name @ ("none" | "frozen")) => Ok(name),
            _ => Err("temperature_modifier: not none or frozen"),
        })
        .transpose()?;
    // The game keeps these as small numbers, so 0.8 is compared as it is there.
    let inside = |side: Option<(f64, f64)>, value: &Value| {
        side.is_none_or(|(from, to)| {
            float(value).is_ok_and(|value| (from as f32..=to as f32).contains(&(value as f32)))
        })
    };
    let ids = world.registry("biomes").ids();
    Ok(ids
        .into_iter()
        .filter(|id| {
            world.registry("biomes").get(id).is_some_and(|biome| {
                inside(temperature, &biome["temperature"])
                    && inside(downfall, &biome["downfall"])
                    && rain.is_none_or(|rain| biome["has_precipitation"].as_bool() == Some(rain))
                    && modifier.is_none_or(|name| biome["temperature_modifier"].as_str().unwrap_or("none") == name)
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::world::tests::world;

    #[test]
    fn targets() {
        let mut world = world(&[
            ("biomes", "a:hot", json!({"temperature": 2.0, "downfall": 0.0, "has_precipitation": false, "features": [[], ["a:ore"]]})),
            ("biomes", "a:cold", json!({"temperature": 0.8, "downfall": 0.4, "has_precipitation": true, "temperature_modifier": "frozen", "features": ["#a:ores"]})),
        ]);
        world.add_tag("worldgen/biome", "a:all", json!({"values": ["a:hot", "a:cold"]}));
        world.add_tag("worldgen/placed_feature", "a:ores", json!({"values": ["a:ore"]}));
        let mut of = |target: Value| ids(&mut world, "biomes", "worldgen/biome", &target);
        assert_eq!(of(json!("a:hot")).unwrap(), ["a:hot"]);
        assert_eq!(of(json!("#a:all")).unwrap(), ["a:hot", "a:cold"]);
        assert_eq!(of(json!({"type": "lithostitched:any"})).unwrap(), ["a:cold", "a:hot"]);
        assert_eq!(of(json!({"type": "lithostitched:holder_set", "set": ["a:cold"]})).unwrap(), ["a:cold"]);
        assert_eq!(of(json!({"type": "lithostitched:regex", "pattern": "a:c.*"})).unwrap(), ["a:cold"]);
        // The whole id has to fit.
        assert!(of(json!({"type": "lithostitched:regex", "pattern": "cold"})).unwrap().is_empty());
        assert_eq!(of(json!({"type": "lithostitched:biome/climate", "temperature": 0.8})).unwrap(), ["a:cold"]);
        assert_eq!(of(json!({"type": "lithostitched:biome/climate", "has_precipitation": false})).unwrap(), ["a:hot"]);
        assert_eq!(of(json!({"type": "lithostitched:biome/climate", "temperature_modifier": "frozen"})).unwrap(), ["a:cold"]);
        assert_eq!(of(json!({"type": "lithostitched:biome/has_feature", "feature": "a:ore"})).unwrap(), ["a:cold", "a:hot"]);
        assert!(of(json!("a:gone")).is_err());
    }
}
