//! Density functions: how modifiers wrap one in another, and how this mod's own functions are written in those the game
//! has. What the game has nothing for stays a function of ours (`leaf.rs`).
use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::bounds;
use crate::json::{Read, array, field, full, ours, range, text};
use crate::modifiers::Modifier;
use crate::world::World;

/// The largest number the game takes in a density function.
const MOST: f64 = 1e6;

const WRAPPED: &str = "wrapped_marker";
const ORIGINAL: &str = "original_marker";
const MERGED: &str = "lithostitched:internal/merged";

/// The functions of this pack of modifiers that get wrapped. A wrapper keeps those it names as they were at that moment.
pub fn prepare(world: &mut World, modifiers: &[Modifier]) {
    world.wrapped = modifiers
        .iter()
        .filter(|modifier| modifier.kind == "wrap_density_function")
        .filter_map(|modifier| modifier.file["target_function"].as_str().map(full))
        .collect();
}

/// `wrap_density_function`: the target becomes the wrapper, with the target as it was in place of the marker.
pub fn wrap(world: &mut World, file: &Value) -> Read<()> {
    let wrapper = field(file, "wrapper_function")?.clone();
    // Only a function with a name can be wrapped: nobody else can see another.
    let Some(target) = file.get("target_function").and_then(Value::as_str).map(full) else {
        return field(file, "target_function").map(|_| ());
    };
    let old = world.get("densities", &target).cloned().ok_or_else(|| format!("Unknown density function {target}"))?;
    let new = wrapped(world, &target, old, wrapper)?;
    world.registry("densities").set(&target, new);
    Ok(())
}

/// One function inside another. `name` is what the kept versions are called after.
fn wrapped(world: &mut World, name: &str, old: Value, wrapper: Value) -> Read<Value> {
    let keep = |world: &mut World, what: &str, value: Value| {
        // The game reads one with a name only once, and works it out only once a place.
        if value.is_string() || value.is_number() {
            return value;
        }
        let count = world.registry("densities").ids().len();
        let id = format!("lithostitched:internal/{what}/{}_{count}", name.replace(':', "/"));
        world.registry("densities").set(&id, value);
        Value::String(id)
    };
    let (original, current) = if old["type"] == MERGED {
        let original = old["original"].clone();
        (original, keep(world, "wrapped", old["full"].clone()))
    } else {
        let original = keep(world, "original", old);
        (original.clone(), original)
    };
    let full = replace(world, &wrapper, &original, &current, &mut Vec::new())?;
    Ok(json!({"type": MERGED, "original": original, "full": full}))
}

/// The wrapper with the markers filled in, also those in functions it names.
fn replace(world: &mut World, value: &Value, original: &Value, current: &Value, open: &mut Vec<String>) -> Read<Value> {
    Ok(match value {
        Value::String(name) => {
            let id = full(name);
            if !world.registry("densities").has(&id) || !needs_a_look(world, &id, &mut BTreeSet::new()) {
                return Ok(value.clone());
            }
            if open.contains(&id) {
                return Err(format!("Density function {id} holds itself"));
            }
            open.push(id.clone());
            let inside = world.get("densities", &id).cloned().ok_or_else(|| format!("Can't read density function {id}"))?;
            let inside = replace(world, &inside, original, current, open)?;
            open.pop();
            inside
        }
        Value::Object(fields) => {
            match fields.get("type").and_then(Value::as_str).and_then(ours) {
                Some(WRAPPED) => return Ok(current.clone()),
                Some(ORIGINAL) => return Ok(original.clone()),
                _ => {}
            }
            let mut new = fields.clone();
            for (key, value) in &mut new {
                if !matches!(key.as_str(), "type" | "noise" | "config") {
                    *value = replace(world, value, original, current, open)?;
                }
            }
            Value::Object(new)
        }
        Value::Array(list) => {
            Value::Array(list.iter().map(|one| replace(world, one, original, current, open)).collect::<Read<_>>()?)
        }
        other => other.clone(),
    })
}

/// Whether a function holds a marker, or one that gets wrapped too: then its insides go in, not its name.
fn needs_a_look(world: &mut World, id: &str, seen: &mut BTreeSet<String>) -> bool {
    if world.wrapped.contains(id) {
        return true;
    }
    if !seen.insert(id.to_owned()) {
        return false;
    }
    let Some(value) = world.get("densities", id).cloned() else {
        return false;
    };
    let mut names = Vec::new();
    let marked = names_in(&value, &mut names);
    marked || names.iter().any(|name| needs_a_look(world, name, seen))
}

/// Collects every text that may name a density function; says whether there is a marker.
fn names_in(value: &Value, names: &mut Vec<String>) -> bool {
    match value {
        Value::String(name) => {
            names.push(full(name));
            false
        }
        Value::Array(list) => list.iter().fold(false, |marked, one| names_in(one, names) | marked),
        Value::Object(fields) => {
            let own = matches!(fields.get("type").and_then(Value::as_str).and_then(ours), Some(WRAPPED | ORIGINAL));
            fields.iter().fold(own, |marked, (key, value)| {
                if matches!(key.as_str(), "type" | "noise" | "config" | "axis" | "metric" | "tiling" | "mode") {
                    return marked;
                }
                names_in(value, names) | marked
            })
        }
        _ => false,
    }
}

/// Where 26.4.1 keeps what 26.1.2 has in one list, the noise router.
fn router_place(target: &str) -> Option<(&'static str, &'static str)> {
    Some(match target {
        "barrier" => ("aquifers", "barrier"),
        "fluid_level_floodedness" => ("aquifers", "fluid_level_floodedness"),
        "fluid_level_spread" => ("aquifers", "fluid_level_spread"),
        "lava" => ("aquifers", "lava"),
        "preliminary_surface_level" => ("aquifers", "surface_level"),
        "temperature" => ("noise_router", "temperature"),
        "vegetation" => ("noise_router", "vegetation"),
        "continents" => ("noise_router", "continents"),
        "erosion" => ("noise_router", "erosion"),
        "depth" => ("noise_router", "depth"),
        "ridges" => ("noise_router", "ridges"),
        "final_density" => ("noise_router", "final_density"),
        _ => return None,
    })
}

/// A part of the noise router in 26.4.1's settings of a dimension, by the name that 26.1.2 has for it.
pub fn router_part(settings: &Value, target: &str) -> Option<Value> {
    if let Some(vein) = vein(target) {
        return Some(Value::String(vein.into()));
    }
    let (part, key) = router_place(target)?;
    settings.get(part)?.get(key).cloned()
}

/// The ore veins are density functions with a name now.
fn vein(target: &str) -> Option<&'static str> {
    match target {
        "vein_toggle" => Some("minecraft:overworld/ore_vein/toggle"),
        "vein_ridged" => Some("minecraft:overworld/ore_vein/mask"),
        "vein_gap" => Some("minecraft:overworld/ore_vein/gap"),
        _ => None,
    }
}

/// `wrap_noise_router`: the same for one part of a dimension's noise settings.
pub fn wrap_router(world: &mut World, sorted: &[Modifier], dimension: &str, settings: &str) {
    for modifier in sorted.iter().filter(|modifier| modifier.kind == "wrap_noise_router") {
        if let Err(error) = wrap_one(world, &modifier.file, dimension, settings) {
            world.note(format!("Couldn't apply modifier {}: {error}", modifier.id));
        }
    }
}

fn wrap_one(world: &mut World, file: &Value, dimension: &str, settings: &str) -> Read<()> {
    if full(text(file, "dimension")?) != dimension {
        return Ok(());
    }
    let target = text(file, "target")?;
    let wrapper = field(file, "wrapper_function")?.clone();
    if let Some(vein) = vein(target) {
        return wrap(world, &json!({"target_function": vein, "wrapper_function": wrapper}));
    }
    let (part, key) = router_place(target).ok_or_else(|| format!("Unknown noise router target {target}"))?;
    let old = world
        .get("settings", settings)
        .and_then(|settings| settings.get(part)?.get(key))
        .cloned()
        .ok_or_else(|| format!("{settings} has no {target}"))?;
    if target == "preliminary_surface_level" && old.is_string() {
        // The level of the chunk's surface is worked out from this one too, by its name.
        return wrap(world, &json!({"target_function": old, "wrapper_function": wrapper}));
    }
    let id = format!("lithostitched:internal/router/{}/{target}", dimension.replace(':', "/"));
    // The second to wrap it finds the first one's.
    let name = Value::String(id.clone());
    let current = if old == name { world.get("densities", &id).cloned().unwrap_or(old.clone()) } else { old.clone() };
    let new = wrapped(world, &id, current, wrapper)?;
    world.registry("densities").set(&id, new);
    if let Some(settings) = world.registry("settings").change(settings) {
        settings[part][key] = name;
        // Where a player starts is measured with the same functions, by their names.
        if let (Some(old), Some(points)) = (old.as_str(), settings["spawn_target"].as_array_mut()) {
            for point in points.iter_mut().filter_map(Value::as_object_mut) {
                if let Some(range) = point.remove(old) {
                    point.insert(id.clone(), range);
                }
            }
        }
    }
    Ok(())
}

/// Writes every density function of the world in the game's own where they can be.
pub fn compile_all(world: &mut World) {
    for id in world.registry("densities").ids() {
        if !world.registry("densities").mentions(&id, "lithostitched:") {
            continue;
        }
        let Some(value) = world.registry("densities").get(&id).cloned() else {
            continue;
        };
        match compile(world, &value, false) {
            Ok(new) if new != value => world.registry("densities").set(&id, new),
            Ok(_) => {}
            Err(error) => world.note(format!("Couldn't read density function {id}: {error}")),
        }
    }
    for id in world.registry("settings").ids() {
        let Some(settings) = world.registry("settings").get(&id).cloned() else {
            continue;
        };
        let legacy = settings["legacy_random_source"].as_bool() == Some(true);
        let mut new = settings.clone();
        for part in ["noise_router", "aquifers"] {
            let Some(fields) = new.get_mut(part).and_then(Value::as_object_mut) else {
                continue;
            };
            for value in fields.values_mut() {
                match compile(world, value, legacy) {
                    Ok(compiled) => *value = compiled,
                    Err(error) => world.note(format!("Couldn't read noise settings {id}: {error}")),
                }
            }
        }
        if new != settings {
            world.registry("settings").set(&id, new);
        }
    }
    if world.registries.values().any(|kind| kind.ids().iter().any(|id| kind.mentions(id, bounds::MIX))) {
        with_mistakes(world);
    }
    compile_asked(world);
}

/// Where a condition for a place can be, which may ask a function that is written out there.
const ASKING: [&str; 4] = ["features", "placed_features", "structures", "template_pools"];

/// The functions that conditions for a place ask. The game gets those of the ground in `surface.rs`.
fn compile_asked(world: &mut World) {
    for kind in ASKING {
        for id in world.registry(kind).ids() {
            if !world.registry(kind).mentions(&id, "sample_density") {
                continue;
            }
            let Some(mut value) = world.get(kind, &id).cloned() else { continue };
            match asked(world, &mut value) {
                Ok(true) => world.registry(kind).set(&id, value),
                Ok(false) => {}
                Err(error) => world.note(format!("Couldn't read a density function in {id}: {error}")),
            }
        }
    }
}

fn asked(world: &mut World, value: &mut Value) -> Read<bool> {
    let mut changed = false;
    if value.get("type").and_then(Value::as_str).and_then(ours) == Some("sample_density")
        && let Some(function) = value.get_mut("density_function")
    {
        let new = compile(world, function, false)?;
        let new = bounds::mistakes(world, &new);
        changed = new != *function;
        *function = new;
    }
    match value {
        Value::Array(list) => {
            for one in list {
                changed |= asked(world, one)?;
            }
        }
        Value::Object(fields) => {
            for one in fields.values_mut() {
                changed |= asked(world, one)?;
            }
        }
        _ => {}
    }
    Ok(changed)
}

/// What `mix` does to functions that use one, by its name or written out.
fn with_mistakes(world: &mut World) {
    for id in world.registry("densities").ids() {
        let Some(value) = world.get("densities", &id).cloned() else { continue };
        let new = bounds::mistakes(world, &value);
        if new != value {
            world.registry("densities").set(&id, new);
        }
    }
    for id in world.registry("settings").ids() {
        let Some(mut settings) = world.get("settings", &id).cloned() else { continue };
        let mut changed = false;
        for part in ["noise_router", "aquifers"] {
            for value in settings.get_mut(part).and_then(Value::as_object_mut).into_iter().flat_map(|fields| fields.values_mut()) {
                let new = bounds::mistakes(world, value);
                changed |= new != *value;
                *value = new;
            }
        }
        if changed {
            world.registry("settings").set(&id, settings);
        }
    }
}

/// The function under `key`; the original has some under the names 26.1.2 used.
fn input<'a>(value: &'a Value, key: &str) -> Read<&'a Value> {
    value.get(key).or_else(|| value.get("argument")).ok_or_else(|| format!("No key {key}"))
}

/// One function, with ours written in the game's own where that says the same. `legacy` is for a world whose noises are
/// seeded in the old way (the Nether), which a function of ours has to be told.
pub fn compile(world: &mut World, value: &Value, legacy: bool) -> Read<Value> {
    let fields = match value {
        Value::Object(fields) => fields,
        Value::Array(list) => {
            return Ok(Value::Array(list.iter().map(|one| compile(world, one, legacy)).collect::<Read<_>>()?));
        }
        // One with a name is read under that name. Only where the old seeds count it goes in whole.
        Value::String(name) if legacy && holds_leaf(world, &full(name), &mut BTreeSet::new()) => {
            let inside = world.get("densities", name).cloned().ok_or_else(|| format!("Unknown density function {name}"))?;
            return compile(world, &inside, legacy);
        }
        other => return Ok(other.clone()),
    };
    let kind = fields.get("type").and_then(Value::as_str).and_then(ours).map(str::to_owned);
    let Some(kind) = kind else {
        let mut new = fields.clone();
        for (key, value) in &mut new {
            if !matches!(key.as_str(), "type" | "noise") {
                *value = compile(world, value, legacy)?;
            }
        }
        return Ok(Value::Object(new));
    };
    let mut child = |value: &Value| compile(world, value, legacy);
    Ok(match kind.as_str() {
        "internal/merged" => child(value.get("full").map_or_else(|| field(value, "original"), Ok)?)?,
        "ceil" => json!({"type": "minecraft:ceil", "input": child(input(value, "input")?)?}),
        "floor" => json!({"type": "minecraft:floor", "input": child(input(value, "input")?)?}),
        "sqrt" => {
            // Below nought the root of the other side, below nought: the sign times the root of the size.
            let input = once(child(input(value, "input")?)?);
            json!({
                "type": "minecraft:mul",
                "left": {"type": "minecraft:sign", "input": input},
                "right": {"type": "minecraft:sqrt", "input": {"type": "minecraft:abs", "input": input}},
                bounds::ROOT: true,
            })
        }
        "mix" => json!({
            "type": "minecraft:lerp",
            "alpha": {"type": "minecraft:clamp", "input": child(field(value, "input")?)?, "min": 0.0, "max": 1.0},
            "first": child(field(value, "argument1")?)?,
            "second": child(field(value, "argument2")?)?,
            bounds::MIX: true,
        }),
        "select" => {
            let input = child(field(value, "input")?)?;
            let mut result = child(field(value, "fallback")?)?;
            let selections = array(value, "selections")?;
            if selections.is_empty() {
                return Err("selections: must not be empty".into());
            }
            let input = if selections.len() > 1 { once(input) } else { input };
            for selection in selections.iter().rev() {
                let (from, to) = range(field(selection, "range")?)?;
                result = json!({
                    "type": "minecraft:range_choice",
                    "input": input,
                    "min_inclusive": at_least(from),
                    "max_exclusive": just_above(to),
                    "when_in_range": child(field(selection, "function")?)?,
                    "when_out_of_range": result,
                });
            }
            result
        }
        "axis" | WRAPPED | ORIGINAL => value.clone(),
        "sin" | "cos" => {
            let input = child(input(value, "input")?)?;
            json!({"type": format!("lithostitched:{kind}"), "input": input})
        }
        "shift" => {
            let mut new = json!({"type": "lithostitched:shift"});
            for key in ["input", "shift_x", "shift_y", "shift_z"] {
                new[key] = child(field(value, key)?)?;
            }
            new
        }
        "cellular" => {
            let mut new = value.clone();
            if let Some(condition) = value.get("condition") {
                new["condition"]["function"] = child(field(condition, "function")?)?;
            }
            new
        }
        "fast_noise" => {
            let mut new = value.clone();
            for key in ["shift_x", "shift_y", "shift_z"] {
                if let Some(shift) = value.get(key) {
                    new[key] = child(shift)?;
                }
            }
            if let Some(name) = value["config"].as_str() {
                new["config"] = world
                    .get("lithostitched/fast_noise_config", name)
                    .cloned()
                    .ok_or_else(|| format!("Unknown fast noise config {name}"))?;
            }
            new
        }
        other => return Err(format!("Unknown density function lithostitched:{other}")),
    })
    .map(|mut new: Value| {
        if legacy && new["type"].as_str().and_then(ours).is_some() {
            new["legacy"] = Value::Bool(true);
        }
        new
    })
    .map(|mut new: Value| {
        // One that asks other functions finds them through this.
        if !world.key.is_empty() && crate::leaf::Leaf::read(&new).is_ok_and(|leaf| !leaf.inputs.is_empty()) {
            new["world"] = Value::String(world.key.clone());
        }
        new
    })
}

/// Worked out once a place, however often it's asked for.
pub fn once(input: Value) -> Value {
    if input.is_number() { input } else { json!({"type": "minecraft:cache", "input": input}) }
}

/// The game counts in small numbers. The smallest of those that isn't below `from`.
pub fn at_least(from: f64) -> f32 {
    let from = from.max(-MOST);
    let small = from as f32;
    if f64::from(small) < from { small.next_up() } else { small }
}

/// The smallest that is above `to`.
pub fn just_above(to: f64) -> f32 {
    let to = to.min(MOST);
    let small = to as f32;
    if f64::from(small) > to { small } else { small.next_up().min(MOST as f32) }
}

fn holds_leaf(world: &mut World, id: &str, seen: &mut BTreeSet<String>) -> bool {
    if !seen.insert(id.to_owned()) || !world.registry("densities").has(id) {
        return false;
    }
    if world.registry("densities").mentions(id, "\"lithostitched:") {
        return true;
    }
    let Some(value) = world.get("densities", id).cloned() else {
        return false;
    };
    let mut names = Vec::new();
    names_in(&value, &mut names);
    names.iter().any(|name| holds_leaf(world, name, seen))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers;
    use crate::world::tests::world;

    fn run(world: &mut World, files: &[Value]) {
        let files = files.iter().enumerate().map(|(n, file)| (format!("a:{n}"), file.clone())).collect();
        let modifiers = modifiers::listed(world, files, Vec::new());
        modifiers::apply(world, &modifiers, &[("minecraft:overworld".into(), "minecraft:overworld".into())]);
        assert!(world.notes.is_empty(), "{:?}", world.notes);
        compile_all(world);
    }

    /// The function with every name filled in.
    fn whole(world: &mut World, value: &Value) -> Value {
        match value {
            Value::String(name) if world.registry("densities").has(name) => {
                let inside = world.get("densities", name).unwrap().clone();
                whole(world, &inside)
            }
            Value::Object(fields) => Value::Object(fields.iter().map(|(key, value)| (key.clone(), whole(world, value))).collect()),
            other => other.clone(),
        }
    }

    fn add(left: Value, right: Value) -> Value {
        json!({"type": "minecraft:add", "left": left, "right": right})
    }

    fn marker(name: &str) -> Value {
        json!({"type": format!("lithostitched:{name}")})
    }

    #[test]
    fn wrapping_twice_knows_the_first_and_the_last() {
        let mut world = world(&[
            ("densities", "a:hills", json!({"type": "minecraft:noise", "noise": "a:n"})),
            ("densities", "a:helper", add(marker("wrapped_marker"), json!(1.0))),
        ]);
        run(&mut world, &[
            json!({"type": "lithostitched:wrap_density_function", "target_function": "a:hills", "wrapper_function": "a:helper"}),
            json!({"type": "lithostitched:wrap_density_function", "target_function": "a:hills", "priority": 2000, "wrapper_function": add(marker("wrapped_marker"), marker("original_marker"))}),
        ]);
        let noise = json!({"type": "minecraft:noise", "noise": "a:n"});
        assert_eq!(whole(&mut world, &json!("a:hills")), add(add(noise.clone(), json!(1.0)), noise));
    }

    #[test]
    fn a_condition_can_ask_our_functions() {
        let ask = |function: Value| {
            let condition = json!({"type": "lithostitched:not", "condition": {"type": "lithostitched:sample_density", "density_function": function}});
            json!({"feature": "a:one", "placement": [{"type": "lithostitched:condition", "condition": condition}]})
        };
        let mut world = world(&[("placed_features", "a:one", ask(json!({"type": "lithostitched:floor", "input": "a:hills"})))]);
        compile_all(&mut world);
        assert_eq!(world.get("placed_features", "a:one").unwrap(), &ask(json!({"type": "minecraft:floor", "input": "a:hills"})));
    }

    #[test]
    fn a_wrapper_that_names_its_target_gets_it_as_it_was() {
        let mut world = world(&[("densities", "a:hills", json!({"type": "minecraft:blend_alpha"}))]);
        run(&mut world, &[json!({"type": "lithostitched:wrap_density_function", "target_function": "a:hills", "wrapper_function": add(json!("a:hills"), json!(2.0))})]);
        assert_eq!(whole(&mut world, &json!("a:hills")), add(json!({"type": "minecraft:blend_alpha"}), json!(2.0)));
    }

    #[test]
    fn the_router_and_where_players_start_get_the_wrapped_one() {
        let mut world = world(&[
            ("densities", "a:hills", json!(0.5)),
            ("settings", "minecraft:overworld", json!({"noise_router": {"continents": "a:hills"}, "aquifers": {}, "spawn_target": [{"a:hills": [0, 1]}]})),
        ]);
        let wrap = |dimension: &str, n: f64| json!({"type": "lithostitched:wrap_noise_router", "dimension": dimension, "target": "continents", "wrapper_function": add(marker("wrapped_marker"), json!(n))});
        run(&mut world, &[wrap("overworld", 1.0), wrap("overworld", 2.0), wrap("the_end", 3.0)]);
        let settings = world.get("settings", "minecraft:overworld").unwrap().clone();
        let name = settings["noise_router"]["continents"].clone();
        // Java's table hands back a:1 before a:0.
        assert_eq!(whole(&mut world, &name), add(add(json!(0.5), json!(2.0)), json!(1.0)));
        assert_eq!(settings["spawn_target"], json!([{name.as_str().unwrap(): [0, 1]}]));
        assert_eq!(world.get("densities", "a:hills").unwrap(), &json!(0.5));
    }

    #[test]
    fn our_own_functions_in_the_games() {
        let mut world = World::default();
        let mut of = |value: Value| compile(&mut world, &value, false).unwrap();
        assert_eq!(of(json!({"type": "lithostitched:ceil", "argument": "a:b"})), json!({"type": "minecraft:ceil", "input": "a:b"}));
        let select = of(json!({"type": "lithostitched:select", "input": "a:b", "fallback": 9.0, "selections": [
            {"range": [0.1, 1.0], "function": 1.0}, {"range": {"min_inclusive": 0.5}, "function": {"type": "lithostitched:floor", "input": 2.5}}]}));
        assert_eq!(select["when_in_range"], 1.0);
        assert_eq!(select["max_exclusive"].as_f64().unwrap() as f32, 1.0f32.next_up());
        assert_eq!(select["min_inclusive"].as_f64().unwrap() as f32, 0.1f32);
        assert_eq!(select["when_out_of_range"]["when_in_range"]["type"], "minecraft:floor");
        assert_eq!(select["when_out_of_range"]["max_exclusive"], 1e6);
        assert_eq!(select["when_out_of_range"]["when_out_of_range"], 9.0);
        let mix = of(json!({"type": "lithostitched:mix", "input": "a:b", "argument1": 1.0, "argument2": 2.0}));
        assert_eq!((&mix["type"], &mix["first"], &mix["second"]), (&json!("minecraft:lerp"), &json!(1.0), &json!(2.0)));
        assert!(compile(&mut world, &json!({"type": "lithostitched:unheard_of"}), false).is_err());
    }

    #[test]
    fn the_old_seeds_reach_our_functions_through_a_name() {
        let mut world = world(&[
            ("densities", "a:shifted", json!({"type": "lithostitched:shift", "input": "a:n", "shift_x": 0.0, "shift_y": 0.0, "shift_z": 0.0})),
            ("settings", "minecraft:nether", json!({"legacy_random_source": true, "noise_router": {"continents": "a:shifted", "erosion": "a:n"}})),
        ]);
        compile_all(&mut world);
        let router = &world.get("settings", "minecraft:nether").unwrap()["noise_router"];
        assert_eq!(router["continents"]["legacy"], true);
        assert_eq!(router["erosion"], "a:n");
    }
}
