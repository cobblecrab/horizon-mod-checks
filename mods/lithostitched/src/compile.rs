//! Writes features, block pickers and block questions of this mod in the game's own words wherever those say exactly the
//! same. What the game has no words for stays a piece of ours, which `src/game/` runs, with the world's key beside it.
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::json::{Read, array, field, full, int, int_range, ours, text, weighted};
use crate::predicates::{holds_ours, place};
use crate::world::World;

/// The kinds of entries in which a feature, a picker or a question can be. The pickers come last: the others read them as they
/// were.
const KINDS: [&str; 3] = ["features", "placed_features", "state_providers"];

/// The game takes questions in questions only this deep, and a question that gets too large is no longer quick.
const LARGEST: usize = 2048;

pub fn compile_all(world: &mut World) {
    world.odd = odd(world);
    let odd: Vec<String> = world.odd.keys().map(|name| format!("\"{name}\"")).collect();
    for kind in KINDS {
        for id in world.registry(kind).ids() {
            let named = |world: &mut World| odd.iter().any(|name| world.registry(kind).mentions(&id, name));
            if !world.registry(kind).mentions(&id, "lithostitched:") && !named(world) {
                continue;
            }
            let Some(value) = world.get(kind, &id).cloned() else { continue };
            let new = thing(world, &value).and_then(|new| match kind {
                "features" => drawn(world, new),
                // Nobody asks for this one by its name any more.
                "state_providers" if crate::asked::left(&new) => Ok(json!({"type": "minecraft:simple", "state": "minecraft:air"})),
                _ => Ok(new),
            });
            match new {
                Ok(new) if new == value => {}
                Ok(new) => world.registry(kind).set(&id, new),
                Err(error) => {
                    world.note(format!("{kind} {id}: {error}"));
                    // The rest of the world still gets made.
                    if kind == "features" {
                        world.registry(kind).set(&id, nothing());
                    } else if kind == "placed_features" {
                        world.registry(kind).set(&id, json!({"feature": nothing(), "placement": []}));
                    }
                }
            }
        }
    }
    // Everything with a step in it that looks at the land, or that can reach too far, also when that is in something it names.
    let mut names: Vec<String> = TOLD.iter().map(|name| format!("lithostitched:{name}")).collect();
    let mut looking = BTreeSet::new();
    while let Some(name) = names.pop() {
        let name = format!("\"{name}\"");
        for kind in ["placed_features", "features"] {
            for id in world.registry(kind).ids() {
                if world.registry(kind).mentions(&id, &name) && looking.insert((kind, id.clone())) {
                    names.push(id);
                }
            }
        }
    }
    for (kind, id) in looking {
        let Some(mut value) = world.get(kind, &id).filter(|_| kind == "placed_features").cloned() else { continue };
        if let Some(steps) = value.get_mut("placement").and_then(Value::as_array_mut) {
            steps.insert(0, json!({"type": START, "name": id}));
            world.registry(kind).set(&id, value);
        }
    }
}

/// The pickers with a name that the game can't draw from as the original does. They go into what names them.
fn odd(world: &mut World) -> BTreeMap<String, Value> {
    let mut found = BTreeMap::new();
    for id in world.registry("state_providers").ids() {
        if !world.registry("state_providers").mentions(&id, "lithostitched:") {
            continue;
        }
        let Some(value) = world.get("state_providers", &id).cloned() else { continue };
        if thing(world, &value).is_ok_and(|new| crate::asked::left(&new) || crate::draws::inside(&new)) {
            found.insert(id, value);
        }
    }
    found
}

/// Under these there is never a picker.
const NO_PICKER: [&str; 9] = ["biomes", "blocks", "feature", "features", "loot_table", "structure", "tag", "type", "vegetation_feature"];

/// One of ours that the game has no words for, as `asked.rs` reads it: as it is, with what it names in it.
fn as_it_is(world: &mut World, value: &Value, depth: usize) -> Read<Value> {
    if depth > 32 {
        return Err("A picker that has itself in it".into());
    }
    Ok(match value {
        Value::Array(list) => Value::Array(list.iter().map(|one| as_it_is(world, one, depth + 1)).collect::<Read<_>>()?),
        Value::Object(fields) => {
            let mut new = Map::new();
            for (key, inner) in fields {
                let inner = if NO_PICKER.contains(&key.as_str()) { inner.clone() } else { as_it_is(world, inner, depth + 1)? };
                new.insert(key.clone(), inner);
            }
            Value::Object(new)
        }
        Value::String(name) => match world.get("state_providers", name).cloned() {
            Some(named) => as_it_is(world, &named, depth + 1)?,
            None => value.clone(),
        },
        other => other.clone(),
    })
}

/// What has to know which chunk is being filled, or what for.
const TOLD: [&str; 11] = [
    "condition",
    "dungeon",
    "internal/predicate",
    "internal/scan",
    "internal/theirs",
    "internal/tree",
    "large_dripstone",
    "ore",
    "structure_template",
    "vines",
    "well",
];

/// A step that only remembers which chunk is being filled, and with what. Those behind it can't ask the game that.
const START: &str = "lithostitched:internal/start";

fn nothing() -> Value {
    json!({"type": "lithostitched:internal/no"})
}

/// Anything but a step in a `placement` list.
fn thing(world: &mut World, value: &Value) -> Read<Value> {
    match value {
        Value::Array(list) => Ok(Value::Array(list.iter().map(|one| thing(world, one)).collect::<Read<_>>()?)),
        Value::Object(fields) => {
            if let Some(name) = fields.get("type").and_then(Value::as_str).and_then(ours) {
                return own(world, name, value);
            }
            if of_ours(value, "foliage_placer") || of_ours(value, "root_placer") {
                return tree(world, value);
            }
            let mut new = Map::new();
            for (key, inner) in fields {
                let inner = match (key.as_str(), inner) {
                    ("placement", Value::Array(steps)) => {
                        Value::Array(steps.iter().map(|one| step(world, one)).collect::<Read<_>>()?)
                    }
                    ("feature" | "vegetation_feature", Value::Object(_)) => {
                        let inner = thing(world, inner)?;
                        drawn(world, inner)?
                    }
                    (key, Value::String(name)) if !NO_PICKER.contains(&key) && !world.odd.is_empty() => {
                        match world.odd.get(&full(name)).cloned() {
                            Some(odd) => thing(world, &odd)?,
                            None => inner.clone(),
                        }
                    }
                    _ => thing(world, inner)?,
                };
                new.insert(key.clone(), inner);
            }
            Ok(Value::Object(new))
        }
        other => Ok(other.clone()),
    }
}

fn keyed(world: &World, value: &Value) -> Value {
    let mut value = value.clone();
    value["world"] = json!(world.key);
    value
}

fn step(world: &mut World, value: &Value) -> Read<Value> {
    match ours(text(value, "type")?) {
        Some("condition" | "noise_slope" | "offset") => Ok(keyed(world, value)),
        Some(name) if name.starts_with("internal/") => Ok(value.clone()),
        Some(other) => Err(format!("Unknown placement modifier lithostitched:{other}")),
        None if holds_ours(value) => {
            let new = thing(world, value)?;
            if !crate::asked::left(&new) {
                return Ok(new);
            }
            // One the game can't ask becomes a step of ours that asks the same.
            match full(text(value, "type")?).as_str() {
                "minecraft:block_predicate_filter" => {
                    Ok(keyed(world, &json!({"type": "lithostitched:internal/predicate", "predicate": field(value, "predicate")?})))
                }
                "minecraft:environment_scan" => {
                    let mut new = keyed(world, value);
                    new["type"] = json!("lithostitched:internal/scan");
                    Ok(new)
                }
                other => Err(format!("Something of Lithostitched can't be used in {other}")),
            }
        }
        None => thing(world, value),
    }
}

/// Whether this part of a tree is one the game doesn't have.
fn of_ours(tree: &Value, part: &str) -> bool {
    let kind = tree.get(part).and_then(|part| part.get("type")).and_then(Value::as_str);
    kind.and_then(ours).is_some()
}

/// A tree with branches or roots of ours. The game only knows its own kinds, so `src/game/trees/` grows the whole tree.
fn tree(world: &mut World, value: &Value) -> Read<Value> {
    if !matches!(text(value, "type")?, "minecraft:tree" | "tree") {
        return Err("Branches and roots of Lithostitched only go on a tree".into());
    }
    let picked = only_pickers(world, value)?;
    let mut new = keyed(world, &picked);
    new["type"] = json!("lithostitched:internal/tree");
    let decorators = value.get("decorators").and_then(Value::as_array);
    let pale = |one: &Value| matches!(one["type"].as_str(), Some("minecraft:pale_moss" | "pale_moss"));
    if decorators.is_some_and(|all| all.iter().any(pale))
        && let Some(patch) = world.get("features", PALE_MOSS).cloned()
    {
        new["lithostitched:pale_moss_patch"] = written_out(world, &patch, 0)?;
    }
    Ok(new)
}

const PALE_MOSS: &str = "minecraft:pale_moss_patch";

/// A feature with every feature it names written in it, as a feature of ours can't ask the game for one by its name.
fn written_out(world: &mut World, value: &Value, depth: usize) -> Read<Value> {
    if depth > 32 {
        return Err("A feature that has itself in it".into());
    }
    match value {
        Value::Array(list) => list.iter().map(|one| written_out(world, one, depth + 1)).collect(),
        Value::Object(fields) => {
            let mut new = Map::new();
            for (key, inner) in fields {
                let named = match (key.as_str(), inner) {
                    ("feature" | "vegetation_feature", Value::String(name)) => {
                        let kind = if fields.contains_key("placement") { "features" } else { "placed_features" };
                        world.get(kind, name).cloned()
                    }
                    _ => None,
                };
                new.insert(key.clone(), written_out(world, named.as_ref().unwrap_or(inner), depth + 1)?);
            }
            Ok(Value::Object(new))
        }
        other => Ok(other.clone()),
    }
}

fn own(world: &mut World, name: &str, value: &Value) -> Read<Value> {
    let config = crate::features::config(value);
    match name {
        "dungeon" | "large_dripstone" | "ore" | "structure_template" | "vines" | "well" => {
            let mut flat = config.clone();
            flat["type"] = json!(format!("lithostitched:{name}"));
            Ok(keyed(world, &flat))
        }
        "composite" => composite(world, config),
        "placed" => placed(world, value),
        "select" => select(world, config),
        "weighted_selector" => {
            let mut features = Vec::new();
            for (data, weight) in weighted(field(config, "features")?)? {
                features.push(json!({"data": thing(world, &data)?, "weight": weight}));
            }
            Ok(json!({"type": "minecraft:weighted_random_selector", "features": features}))
        }
        "random_block" => Ok(json!({"type": "minecraft:random_block", "blocks": field(value, "blocks")?})),
        "weighted" => pickers(world, value).or_else(|_| as_it_is(world, value, 0)),
        other if other.starts_with("internal/") => Ok(value.clone()),
        _ => question(world, name, value).or_else(|error| if crate::asked::is_question(name) { as_it_is(world, value, 0) } else { Err(error) }),
    }
}

// ----------------------------------------------------------------------------------------------- choosing features

fn placed(world: &mut World, value: &Value) -> Read<Value> {
    // 26.1.2 has the placed feature itself as the settings: an id, or one written out. 26.4.1 has it under `feature`.
    let inner = value.get("config").unwrap_or(value);
    let feature = if inner.is_string() {
        inner.clone()
    } else if inner.get("placement").is_some() {
        json!({"feature": field(inner, "feature")?, "placement": inner["placement"]})
    } else {
        field(inner, "feature")?.clone()
    };
    Ok(json!({"type": "minecraft:sequence", "features": [thing(world, &feature)?]}))
}

/// A list of placed features: a tag, one, or several.
fn listed(world: &mut World, value: &Value) -> Read<Vec<Value>> {
    match value {
        Value::String(name) if name.starts_with('#') => {
            Ok(world.holders("worldgen/placed_feature", value)?.into_iter().map(Value::String).collect())
        }
        Value::Array(list) => list.iter().map(|one| thing(world, one)).collect(),
        one => Ok(vec![thing(world, one)?]),
    }
}

fn step_of(kind: &str) -> Value {
    json!({"feature": {"type": format!("lithostitched:internal/{kind}")}, "placement": []})
}

/// `internal/begin` starts counting, `internal/count` adds one, `internal/gate` lets a place through while the count is
/// what it asks, and `internal/end` stops. All of them draw no number, and `begin` and `end` count as nothing placed.
fn counted(steps: impl IntoIterator<Item = Value>) -> Value {
    let mut features = vec![step_of("begin")];
    features.extend(steps);
    features.push(step_of("end"));
    json!({"type": "minecraft:overlay", "features": features})
}

fn gate(count: usize) -> Value {
    json!({"type": "lithostitched:internal/gate", "count": count})
}

fn composite(world: &mut World, config: &Value) -> Read<Value> {
    let features = listed(world, field(config, "features")?)?;
    if features.is_empty() {
        return Ok(nothing());
    }
    let on_failure = match config.get("placement_type").and_then(Value::as_str) {
        Some("cancel_on_failure") => true,
        Some("cancel_on_success") => false,
        // A name it doesn't know counts as the usual one.
        _ => return Ok(json!({"type": "minecraft:overlay", "features": features})),
    };
    Ok(counted(features.into_iter().enumerate().map(|(n, feature)| {
        // Each success adds one. The next goes on after as many successes as there were features, or after none.
        json!({
            "feature": {"type": "minecraft:sequence", "features": [feature, step_of("count")]},
            "placement": [gate(if on_failure { n } else { 0 })],
        })
    })))
}

fn select(world: &mut World, config: &Value) -> Read<Value> {
    let mut steps = Vec::new();
    for pair in array(config, "features")? {
        let feature = thing(world, field(pair, "feature")?)?;
        let asks = json!({"type": "minecraft:block_predicate_filter", "predicate": field(pair, "predicate")?});
        // It counts as placed as soon as its question is answered with yes.
        steps.push(json!({
            "feature": {"type": "minecraft:overlay", "features": [feature, step_of("yes")]},
            "placement": [gate(0), step(world, &asks)?, {"type": "lithostitched:internal/count"}],
        }));
    }
    Ok(counted(steps))
}

// -------------------------------------------------------------------------------------------------- picking blocks

/// A picker that always gives one block.
fn steady(value: &Value) -> Option<&Value> {
    match value.get("type").and_then(Value::as_str) {
        None => Some(value),
        Some("minecraft:simple" | "simple") => value.get("state"),
        Some("minecraft:simple_state_provider" | "simple_state_provider") => value.get("state"),
        Some(_) => None,
    }
}

fn common(one: u64, other: u64) -> u64 {
    if other == 0 { one } else { common(other, one % other) }
}

/// A block with its weight, and the property that gets a number by chance with its values.
type Picked = ((Value, i32), Option<(Value, Value)>);

/// What a picker can give, as one flat list with the same odds, as the game's own list only holds blocks. Beside it how the
/// original draws: `null` for one block, a number for one of so many, and a list with its weights and what is in each.
fn spread(world: &mut World, value: &Value, depth: usize) -> Read<(Vec<Picked>, Value)> {
    if depth > 8 {
        return Err("Too many weighted lists inside each other".into());
    }
    if let Value::String(name) = value
        && let Some(named) = world.get("state_providers", name).cloned()
    {
        return spread(world, &named, depth + 1);
    }
    let air = || (vec![((json!({"id": "minecraft:air"}), 1), None)], Value::Null);
    let kind = value.get("type").and_then(Value::as_str).unwrap_or_default();
    Ok(match kind.split_once(':').map_or(kind, |(_, kind)| kind) {
        "weighted" | "weighted_state_provider" => {
            let entries = weighted(field(value, "entries")?)?;
            let mut lists = Vec::new();
            for (entry, weight) in entries.iter().filter(|(_, weight)| *weight > 0) {
                let (list, draws) = spread(world, entry, depth + 1)?;
                let total: u64 = list.iter().map(|((_, weight), _)| *weight as u64).sum();
                lists.push((list, *weight as u64, total, draws));
            }
            if lists.is_empty() {
                return Ok(air());
            }
            let mut scale = 1;
            for (_, weight, total, _) in &lists {
                let needed = total / common(*total, *weight);
                scale = scale / common(scale, needed) * needed;
                if scale > i32::MAX as u64 {
                    return Err("The weights in a weighted list are too different".into());
                }
            }
            let mut found = Vec::new();
            let (mut weights, mut inside) = (Vec::new(), Vec::new());
            for (list, weight, total, draws) in lists {
                weights.push(weight);
                inside.push(draws);
                for ((state, part), number) in list {
                    let weight = i32::try_from(weight * scale / total * part as u64).map_err(|_| "The weights in a weighted list are too large")?;
                    found.push(((state, weight), number));
                }
            }
            if found.iter().map(|((_, weight), _)| *weight as i64).sum::<i64>() > i32::MAX as i64 {
                return Err("The weights in a weighted list are too large".into());
            }
            (found, json!({"weights": weights, "inside": inside}))
        }
        "random_block" => {
            let blocks = field(value, "blocks")?;
            let names = match blocks {
                Value::String(name) => match name.strip_prefix('#') {
                    Some(tag) => world.tag("block", tag),
                    None => vec![name.clone()],
                },
                _ => array(value, "blocks")?.iter().map(|name| name.as_str().map(str::to_owned).ok_or("blocks: not a name".to_owned())).collect::<Read<_>>()?,
            };
            if names.is_empty() {
                return Ok(air());
            }
            let draws = json!(names.len());
            (names.into_iter().map(|name| ((json!({"id": name}), 1), None)).collect(), draws)
        }
        "randomized_int" | "randomized_int_state_provider" => {
            let new = (field(value, "property")?.clone(), field(value, "values")?.clone());
            let (mut found, draws) = spread(world, field(value, "source")?, depth + 1)?;
            if found.iter().any(|(_, number)| number.is_some()) {
                return Err("A block that gets two random numbers can't be used in a weighted list here".into());
            }
            for (_, number) in &mut found {
                *number = Some(new.clone());
            }
            (found, draws)
        }
        _ => {
            let state = steady(value).ok_or("A weighted list with a picker inside that looks at the place can't be used here")?;
            (vec![((state.clone(), 1), None)], Value::Null)
        }
    })
}

fn pickers(world: &mut World, value: &Value) -> Read<Value> {
    let entries = weighted(field(value, "entries")?)?;
    if entries.iter().all(|(_, weight)| *weight == 0) {
        return Ok(json!({"type": "minecraft:simple", "state": {"id": "minecraft:air"}}));
    }
    let mut states = Vec::new();
    // The number a picked block gets by chance afterwards: its property and its values.
    let mut number: Option<(Value, Value)> = None;
    let (picked, draws) = spread(world, value, 0)?;
    for ((state, weight), new) in picked {
        if let Some(new) = &new {
            if number.as_ref().is_some_and(|other| other != new) {
                return Err("A weighted list with two kinds of random numbers can't be used here".into());
            }
            number = Some(new.clone());
        }
        states.push((state, weight, new.is_some()));
    }
    if let Some((property, _)) = &number {
        // The number goes to every block that has the property, so the others may not have it.
        let property = property.as_str().ok_or("property: not a string")?;
        for (state, _, randomized) in &states {
            let name = state.as_str().or_else(|| state["id"].as_str()).or_else(|| state["Name"].as_str()).unwrap_or_default();
            if !randomized && world.block_has(name, property) {
                return Err(format!("A weighted list in which only some blocks get a random {property} can't be used here"));
            }
        }
    }
    let nested = draws["inside"].as_array().is_some_and(|inside| inside.iter().any(|one| !one.is_null()));
    let times = if nested { crate::draws::times(states.iter().map(|(_, weight, _)| *weight), &draws)? } else { 1 };
    let entries: Vec<Value> = states.into_iter().map(|(data, weight, _)| json!({"data": data, "weight": weight * times})).collect();
    let mut list = json!({"type": "minecraft:weighted", "entries": entries});
    if nested {
        list[crate::draws::KEY] = draws;
    }
    Ok(match number {
        Some((property, values)) => json!({"type": "minecraft:randomized_int", "source": list, "property": property, "values": values}),
        None => list,
    })
}

/// Only the pickers in a value, in the game's own words.
fn only_pickers(world: &mut World, value: &Value) -> Read<Value> {
    match value {
        Value::Array(list) => list.iter().map(|one| only_pickers(world, one)).collect(),
        Value::Object(fields) => match fields.get("type").and_then(Value::as_str).and_then(ours) {
            Some("weighted" | "random_block") => thing(world, value),
            _ => {
                let mut new = Map::new();
                for (key, inner) in fields {
                    new.insert(key.clone(), only_pickers(world, inner)?);
                }
                Ok(Value::Object(new))
            }
        },
        other => Ok(other.clone()),
    }
}

/// A feature of the game with a list inside a list in it runs with the original's draws, and one with something of ours that the
/// game has no words for gets our answers. Both need a shell of ours.
fn drawn(world: &mut World, feature: Value) -> Read<Value> {
    if feature.get("placement").is_some() || !(crate::draws::inside(&feature) || crate::asked::left(&feature)) {
        return Ok(feature);
    }
    let whole = written_out(world, &feature, 0)?;
    Ok(keyed(world, &json!({"type": "lithostitched:internal/theirs", "feature": whole})))
}

// ----------------------------------------------------------------------------------------------- asking about blocks

fn moved(question: Value, by: [i32; 3]) -> Value {
    if by == [0; 3] {
        return question;
    }
    json!({"type": "minecraft:volume_match", "min": by, "max": by, "match": question})
}

fn all(questions: Vec<Value>) -> Value {
    json!({"type": "minecraft:all_of", "predicates": questions})
}

fn any(questions: Vec<Value>) -> Value {
    json!({"type": "minecraft:any_of", "predicates": questions})
}

fn not(question: Value) -> Value {
    json!({"type": "minecraft:not", "predicate": question})
}

/// Whether at least `count` of the questions get a yes.
fn at_least(questions: &[Value], count: usize) -> Value {
    if count == 0 {
        return json!({"type": "minecraft:true"});
    }
    if count == questions.len() {
        return all(questions.to_vec());
    }
    if count > questions.len() {
        return not(json!({"type": "minecraft:true"}));
    }
    if count == 1 {
        return any(questions.to_vec());
    }
    let (first, rest) = questions.split_first().expect("more questions than one");
    any(vec![all(vec![first.clone(), at_least(rest, count - 1)]), at_least(rest, count)])
}

/// How many questions `at_least` writes.
fn size(questions: usize, count: usize) -> usize {
    let mut row = vec![0_usize; count + 1];
    for all in 0..=questions {
        for asked in (0..=count).rev() {
            row[asked] = match asked {
                0 => 1,
                1 => all + 1,
                _ if asked >= all => all + 1,
                _ => row[asked].saturating_add(row[asked - 1]).saturating_add(3),
            };
        }
    }
    row[count]
}

fn counting(questions: &[Value], (least, most): (i32, i32)) -> Read<Value> {
    let all_of_them = questions.len();
    let least = least.max(0) as usize;
    if most < least as i32 {
        return Ok(not(json!({"type": "minecraft:true"})));
    }
    let most = most as usize;
    let ends = most < all_of_them;
    if size(all_of_them, least) + if ends { size(all_of_them, most + 1) } else { 0 } > LARGEST {
        return Err("Counting this many blocks can't be used here".into());
    }
    let mut both = Vec::new();
    if least > 0 {
        both.push(at_least(questions, least));
    }
    if ends {
        both.push(not(at_least(questions, most + 1)));
    }
    Ok(if both.len() == 1 { both.remove(0) } else { all(both) })
}

fn question(world: &mut World, name: &str, value: &Value) -> Read<Value> {
    match name {
        "matching_biomes" => Ok(json!({"type": "minecraft:matching_biomes", "biomes": field(value, "biomes")?})),
        "offset" => {
            let inner = thing(world, field(value, "predicate")?)?;
            Ok(moved(inner, place(field(value, "offset")?)?))
        }
        "multiple_of" => {
            let inner = array(value, "predicates")?.iter().map(|one| thing(world, one)).collect::<Read<Vec<_>>>()?;
            counting(&inner, int_range(field(value, "allowed_count")?)?)
        }
        "grid" => {
            let inner = thing(world, field(value, "predicate")?)?;
            let radius = int(field(value, "radius")?)?;
            let between = int(field(value, "distance_between_points")?)?;
            if radius < 1 || between < 1 {
                return Err("Value must be positive".into());
            }
            let (least, most) = int_range(field(value, "allowed_count")?)?;
            let along: Vec<i32> = (-radius..=radius).step_by(between as usize).collect();
            let count = along.len().saturating_mul(along.len()).min(i32::MAX as usize) as i32;
            let volume = |question: Value| {
                json!({"type": "minecraft:volume_match", "min": [-radius, 0, -radius], "max": [radius, 0, radius], "match": question})
            };
            // Every block of a full square, or none of them: the game has one question for that.
            if between == 1 && least >= count && most >= count {
                return Ok(if least == count { volume(inner) } else { not(json!({"type": "minecraft:true"})) });
            }
            if between == 1 && least <= 0 && most == 0 {
                return Ok(volume(not(inner)));
            }
            if between == 1 && least == 1 && most >= count {
                return Ok(not(volume(not(inner))));
            }
            if between == 1 && least <= 0 && most == count - 1 {
                return Ok(not(volume(inner)));
            }
            if count as usize > LARGEST {
                return Err("Counting this many blocks can't be used here".into());
            }
            let mut spots = Vec::new();
            for x in &along {
                for z in &along {
                    spots.push(moved(inner.clone(), [*x, 0, *z]));
                }
            }
            counting(&spots, (least, most))
        }
        "block_state" | "in_structure" | "random_chance" => {
            Err(format!("The block question lithostitched:{name} can't be used here"))
        }
        _ => Err(format!("Unknown type lithostitched:{name}")),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::land::tests::{Field, Simple};
    use crate::land::{Land, Maker, Predicate};
    use crate::predicates::predicate;
    use crate::world::tests::world;

    /// The game's questions that `Simple` lacks, put together from ours.
    struct Game;
    impl Game {
        fn ask(&self, value: &Value, land: &mut Field, at: [i32; 3]) -> bool {
            let inner = |key: &str| value[key].as_array().unwrap().clone();
            match value["type"].as_str().unwrap() {
                "minecraft:true" => true,
                "minecraft:not" => !self.ask(&value["predicate"], land, at),
                "minecraft:all_of" => inner("predicates").iter().all(|one| self.ask(one, land, at)),
                "minecraft:any_of" => inner("predicates").iter().any(|one| self.ask(one, land, at)),
                "minecraft:volume_match" => {
                    let (low, high) = (place(&value["min"]).unwrap(), place(&value["max"]).unwrap());
                    (low[0]..=high[0]).all(|x| {
                        (low[1]..=high[1]).all(|y| {
                            (low[2]..=high[2]).all(|z| self.ask(&value["match"], land, [at[0] + x, at[1] + y, at[2] + z]))
                        })
                    })
                }
                _ => {
                    let simple: Arc<dyn Predicate> = Simple.predicate(value).unwrap();
                    simple.test(land, at)
                }
            }
        }
    }

    fn stone() -> Value {
        json!({"type": "minecraft:matching_blocks", "blocks": "stone"})
    }

    #[test]
    fn questions_say_the_same_in_the_games_words() {
        let mut land = Field::new("stone");
        for x in -3..4 {
            for z in -3..4 {
                if (x * 5 + z * 3) % 4 == 0 {
                    land.place([x, 10, z], "air");
                }
            }
        }
        let grid = |radius: i32, between: i32, count: Value| {
            json!({"type": "lithostitched:grid", "radius": radius, "distance_between_points": between, "predicate": stone(), "allowed_count": count})
        };
        let mut questions = vec![json!({"type": "lithostitched:offset", "offset": [1, -1, 0], "predicate": stone()})];
        for count in 0..=9 {
            questions.push(grid(1, 1, json!(count)));
            questions.push(grid(1, 1, json!({"min_inclusive": count})));
            questions.push(grid(1, 1, json!({"max_inclusive": count})));
            questions.push(grid(2, 4, json!(count)));
            questions.push(grid(2, 3, json!([1, count.max(1)])));
        }
        let several: Vec<Value> = (0..4).map(|x| json!({"type": "lithostitched:offset", "offset": [x, 0, 1], "predicate": stone()})).collect();
        for count in 0..5 {
            questions.push(json!({"type": "lithostitched:multiple_of", "predicates": several, "allowed_count": count}));
        }
        let mut made = world(&[]);
        let mut compared = 0;
        for one in questions {
            let Ok(game) = thing(&mut made, &one) else { continue };
            assert!(!holds_ours(&game));
            let real = predicate(&Simple, &one).unwrap();
            for x in -2..3 {
                for z in -2..3 {
                    for y in [9, 10, 11] {
                        assert_eq!(Game.ask(&game, &mut land, [x, y, z]), real.test(&mut land, [x, y, z]), "{one} at {x} {y} {z}");
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 4000, "{compared}");
        assert!(land.state([0, 10, 0]) == 0);
        // Too many to write out: that one stays ours.
        assert_eq!(thing(&mut made, &grid(30, 1, json!(7))).unwrap(), grid(30, 1, json!(7)));
    }

    #[test]
    fn pickers_become_the_games_own() {
        let mut world = world(&[]);
        world.properties.insert("a:leaves".into(), vec!["age".into()]);
        let number = json!({"type": "minecraft:randomized_int", "source": {"type": "minecraft:simple", "state": {"id": "a:leaves"}}, "property": "age", "values": 3});
        let mixed = |other: &str| {
            json!({"type": "lithostitched:weighted", "entries": [{"type": "minecraft:simple", "state": {"id": other}}, {"data": number, "weight": 4}]})
        };
        assert_eq!(
            thing(&mut world, &mixed("a:plain")).unwrap(),
            json!({
                "type": "minecraft:randomized_int", "property": "age", "values": 3,
                "source": {"type": "minecraft:weighted", "entries": [{"data": {"id": "a:plain"}, "weight": 1}, {"data": {"id": "a:leaves"}, "weight": 4}]},
            })
        );
        assert_eq!(thing(&mut world, &mixed("a:leaves")).unwrap(), mixed("a:leaves"));
        let empty = thing(&mut world, &json!({"type": "lithostitched:weighted", "entries": []})).unwrap();
        assert_eq!(empty["state"]["id"], "minecraft:air");
        // A list inside a list keeps its odds: 3 in 7 for one block, and 4 in 7 shared by three.
        let inside = json!({"type": "lithostitched:random_block", "blocks": ["a:one", "a:two", "a:three"]});
        let nested = json!({"type": "lithostitched:weighted", "entries": [{"data": {"type": "minecraft:simple", "state": {"id": "a:plain"}}, "weight": 3}, {"data": inside, "weight": 4}]});
        let weights = |value: Value| value["entries"].as_array().unwrap().iter().map(|entry| entry["weight"].as_i64().unwrap()).collect::<Vec<_>>();
        let odds = |list: Vec<i64>| list.iter().map(|weight| weight / list.iter().fold(0, |one, other| common(one, *other as u64)) as i64).collect::<Vec<_>>();
        assert_eq!(odds(weights(thing(&mut world, &nested).unwrap())), [9, 4, 4, 4]);
        let twice = json!({"type": "lithostitched:weighted", "entries": [{"data": nested, "weight": 2}, {"type": "minecraft:simple", "state": {"id": "a:plain"}}]});
        assert_eq!(odds(weights(thing(&mut world, &twice).unwrap())), [18, 8, 8, 8, 21]);
        // The game's feature gets a shell of ours, with everything it needs written in it.
        let bush = json!({"type": "minecraft:simple_block", "to_place": twice});
        let placed = thing(&mut world, &json!({"feature": bush, "placement": []})).unwrap();
        assert_eq!(placed["feature"]["type"], "lithostitched:internal/theirs");
        assert_eq!(placed["feature"]["feature"]["type"], "minecraft:simple_block");
    }

    /// Runs what `composite` and `select` become the way the game runs it.
    fn run(value: &Value, counts: &mut Vec<usize>, log: &mut Vec<String>) -> bool {
        let placed = |value: &Value, counts: &mut Vec<usize>, log: &mut Vec<String>| {
            if let Value::String(name) = value {
                log.push(name.clone());
                return name.starts_with("yes");
            }
            for step in value["placement"].as_array().unwrap() {
                let through = match step["type"].as_str().unwrap() {
                    "lithostitched:internal/gate" => counts.last().copied() == step["count"].as_u64().map(|n| n as usize),
                    "lithostitched:internal/count" => {
                        *counts.last_mut().unwrap() += 1;
                        true
                    }
                    _ => step["predicate"]["type"] == "minecraft:true",
                };
                if !through {
                    return false;
                }
            }
            run(&value["feature"], counts, log)
        };
        let list = value["features"].as_array().cloned().unwrap_or_default();
        match value["type"].as_str().unwrap() {
            "minecraft:sequence" => list.iter().all(|one| placed(one, counts, log)),
            "minecraft:overlay" => list.iter().fold(false, |any, one| placed(one, counts, log) | any),
            "lithostitched:internal/begin" => {
                counts.push(0);
                false
            }
            "lithostitched:internal/end" => {
                counts.pop();
                false
            }
            "lithostitched:internal/count" => {
                *counts.last_mut().unwrap() += 1;
                true
            }
            "lithostitched:internal/yes" => true,
            "lithostitched:internal/no" => false,
            other => panic!("{other}"),
        }
    }

    #[test]
    fn choosing_features_goes_as_in_the_original() {
        let mut made = world(&[]);
        for kind in ["never_cancel", "cancel_on_failure", "cancel_on_success"] {
            for bits in 0..16 {
                let names: Vec<String> = (0..4).map(|n| format!("{}:{n}", if bits >> n & 1 == 1 { "yes" } else { "no" })).collect();
                let (mut order, mut any) = (Vec::new(), false);
                for name in &names {
                    order.push(name.clone());
                    let yes = name.starts_with("yes");
                    any |= yes;
                    if kind == "cancel_on_failure" && !yes || kind == "cancel_on_success" && yes {
                        break;
                    }
                }
                let one = json!({"type": "lithostitched:composite", "config": {"features": names, "placement_type": kind}});
                let (mut counts, mut log) = (Vec::new(), Vec::new());
                let new = thing(&mut made, &one).unwrap();
                assert_eq!(run(&new, &mut counts, &mut log), any, "{kind} {names:?}");
                assert_eq!(log, order, "{kind}");
                assert!(counts.is_empty());
            }
        }
        let pair = |yes: bool, name: &str| {
            json!({"predicate": if yes { json!({"type": "minecraft:true"}) } else { stone() }, "feature": name})
        };
        for (pairs, order, any) in [
            (vec![pair(false, "yes:0"), pair(true, "no:1"), pair(true, "yes:2")], vec!["no:1"], true),
            (vec![pair(false, "yes:0")], vec![], false),
        ] {
            let new = thing(&mut made, &json!({"type": "lithostitched:select", "features": pairs})).unwrap();
            let mut log = Vec::new();
            assert_eq!(run(&new, &mut Vec::new(), &mut log), any);
            assert_eq!(log, order);
        }
    }

    #[test]
    fn steps_and_whole_entries() {
        let chance = json!({"type": "lithostitched:random_chance", "chance": 0.5});
        let filter = json!({"type": "minecraft:block_predicate_filter", "predicate": chance});
        let scan = json!({"type": "minecraft:environment_scan", "direction_of_search": "up", "target_condition": chance, "max_steps": 3});
        let picker = |one: Value| json!({"type": "lithostitched:weighted", "entries": [one, {"data": {"id": "a:block"}, "weight": 4}]});
        let mut world = world(&[
            ("placed_features", "a:one", json!({"feature": "a:one", "placement": [filter, {"type": "lithostitched:offset", "x_offset": 1}]})),
            ("features", "a:one", json!({"type": "lithostitched:placed", "config": "a:two"})),
            ("placed_features", "a:scan", json!({"feature": "a:one", "placement": [scan]})),
            ("features", "a:disk", json!({"type": "minecraft:disk", "target": chance})),
            ("features", "a:named", json!({"type": "minecraft:simple_block", "to_place": "a:odd"})),
            ("state_providers", "a:odd", picker(json!("a:plain"))),
            ("state_providers", "a:plain", json!({"type": "minecraft:noise"})),
            ("features", "a:bad", json!({"type": "minecraft:disk", "target": {"type": "lithostitched:none"}})),
            ("features", "a:well", json!({"type": "lithostitched:well", "config": {"fluid_provider": 3}})),
            ("features", "a:other", json!({"type": "minecraft:disk"})),
        ]);
        world.key = "k".into();
        compile_all(&mut world);
        let placement = world.get("placed_features", "a:one").unwrap()["placement"].clone();
        assert_eq!(placement[0], json!({"type": START, "name": "a:one"}));
        assert_eq!(placement[1], json!({"type": "lithostitched:internal/predicate", "predicate": chance, "world": "k"}));
        assert_eq!(placement[2]["world"], "k");
        assert_eq!(world.get("features", "a:one").unwrap(), &json!({"type": "minecraft:sequence", "features": ["a:two"]}));
        assert_eq!(world.get("features", "a:bad").unwrap(), &nothing());
        assert_eq!(world.get("features", "a:well").unwrap(), &json!({"type": "lithostitched:well", "fluid_provider": 3, "world": "k"}));
        // What the game has no words for goes into a shell of ours, with a picker by its name written out in it.
        let theirs = |feature: Value| json!({"type": "lithostitched:internal/theirs", "feature": feature, "world": "k"});
        assert_eq!(world.get("features", "a:disk").unwrap(), &theirs(json!({"type": "minecraft:disk", "target": chance})));
        let whole = picker(json!({"type": "minecraft:noise"}));
        assert_eq!(world.get("features", "a:named").unwrap(), &theirs(json!({"type": "minecraft:simple_block", "to_place": whole})));
        let step = &world.get("placed_features", "a:scan").unwrap()["placement"][1];
        assert_eq!((&step["type"], &step["target_condition"], &step["world"]), (&json!("lithostitched:internal/scan"), &chance, &json!("k")));
        assert_eq!(world.notes.len(), 1);
    }
}
