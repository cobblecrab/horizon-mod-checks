//! Worldgen modifiers: files with which a mod or a data pack changes what others made. Those for biomes are in `biomes.rs`,
//! because the game lets them wait for the other mods' changes to biomes.
use serde_json::{Map, Value, json};

use crate::java_order::{hash_map_order, identifier_hash, identifier_order};
use crate::json::{Read, array, bool_or_else, field, full, id, ids, int, int_or, one_or_more, ours, text};
use crate::world::World;
use crate::{density, predicate, target};

pub const DEFAULT_PRIORITY: i32 = 1000;
pub const REMOVAL_PRIORITY: i32 = 2000;

/// One modifier that counts in this game.
#[derive(Clone, Debug)]
pub struct Modifier {
    pub id: String,
    /// What it does: `add_features`.
    pub kind: String,
    pub priority: i32,
    pub file: Value,
}

/// The modifiers in the order in which the original goes through them before it looks at their priority. `files` are the
/// data files, `code` what mods add themselves: a file with the same id wins.
pub fn listed(world: &mut World, files: Vec<(String, Value)>, code: Vec<(String, Value)>) -> Vec<Modifier> {
    let mut all: Vec<(String, Value)> = files.into_iter().filter(|(_, file)| predicate::counts(world, file)).collect();
    all.sort_by(|(a, _), (b, _)| identifier_order(a, b));
    for (id, file) in code {
        // One from code has no file to skip, so its predicate says nothing here, as in the original.
        if !all.iter().any(|(other, _)| *other == id) {
            all.push((id, file));
        }
    }
    let mut modifiers = Vec::new();
    for (id, file) in all {
        match read(&id, file) {
            Ok(modifier) => modifiers.push(modifier),
            Err(error) => world.note(format!("Couldn't read modifier {id}: {error}")),
        }
    }
    hash_map_order(modifiers, |modifier| identifier_hash(&modifier.id))
}

fn read(id: &str, file: Value) -> Read<Modifier> {
    let name = text(&file, "type")?;
    let kind = match ours(name) {
        Some(kind) => kind.to_owned(),
        None if crate::api::modifier_kind(name).is_some() => full(name),
        None => return Err(format!("Unknown modifier {name}")),
    };
    let priority = match kind.as_str() {
        "no_op" => 0,
        "internal/compile_raw_templates" | "internal/rereference_noise_settings" => i32::MAX,
        "remove_biome_spawns" | "remove_features" | "remove_structure_set_entries" => {
            int_or(&file, "priority", REMOVAL_PRIORITY)?
        }
        _ => int_or(&file, "priority", DEFAULT_PRIORITY)?,
    };
    Ok(Modifier { id: id.to_owned(), kind, priority, file })
}

/// The lowest priority first; the same priority keeps the order it had.
pub fn by_priority(modifiers: &[Modifier]) -> Vec<Modifier> {
    let mut sorted = modifiers.to_vec();
    sorted.sort_by_key(|modifier| modifier.priority);
    sorted
}

/// Runs every modifier but those that wait for the other mods' changes to biomes (`biomes::late`), then the surface rules.
/// `settings` names the noise settings of each dimension.
pub fn apply(world: &mut World, modifiers: &[Modifier], settings: &[(String, String)]) {
    let sorted = by_priority(modifiers);
    density::prepare(world, &sorted);
    for modifier in &sorted {
        world.debug(|| format!("Applying modifier with id: {}", modifier.id));
        if let Err(error) = one(world, modifier) {
            world.note(format!("Couldn't apply modifier {}: {error}", modifier.id));
        }
    }
    for (dimension, settings) in settings {
        surface_rules(world, &sorted, dimension, settings);
        density::wrap_router(world, &sorted, dimension, settings);
    }
}

fn one(world: &mut World, modifier: &Modifier) -> Read<()> {
    let file = &modifier.file;
    match modifier.kind.as_str() {
        "add_processor_list_processors" => {
            let more = processors(world, field(file, "processors")?)?;
            each(world, "processor_lists", "worldgen/processor_list", file, "processor_lists", |_, list| {
                add(list_of(list, "processors"), &more);
                Ok(())
            })
        }
        "add_structure_set_entries" => {
            let more = array(file, "entries")?.clone();
            each(world, "structure_sets", "worldgen/structure_set", file, "structure_sets", |_, set| {
                add(list_of(set, "structures"), &more);
                Ok(())
            })
        }
        "remove_structure_set_entries" => {
            let gone = ids(field(file, "structures")?)?;
            each(world, "structure_sets", "worldgen/structure_set", file, "structure_sets", |_, set| {
                list_of(set, "structures")
                    .retain(|entry| !entry["structure"].as_str().is_some_and(|id| gone.contains(&full(id))));
                Ok(())
            })
        }
        "add_structure_templates" => {
            let more: Vec<Value> = ids(field(file, "templates")?)?.into_iter().map(Value::String).collect();
            let kind = "lithostitched/template_list";
            each(world, kind, kind, file, "targets", |_, list| {
                if let Value::Array(list) = list {
                    list.extend(more.iter().cloned());
                }
                Ok(())
            })
        }
        "add_template_pool_elements" => {
            let mut more = array(file, "elements")?.clone();
            for (number, element) in more.iter_mut().enumerate() {
                // How often such a piece may come counts for all these pools together.
                if element["element"]["element_type"].as_str().is_some_and(|kind| ours(kind).is_some_and(|kind| kind != "feature")) {
                    element["element"][crate::jigsaw::ADDED] = format!("{} {number}", modifier.id).into();
                }
                let weight = int(field(element, "weight")?)?;
                if !(1..=150).contains(&weight) {
                    return Err(format!("Value {weight} outside of range [1:150]"));
                }
            }
            each(world, "template_pools", "worldgen/template_pool", file, "template_pools", |_, pool| {
                add(list_of(pool, "elements"), &more);
                Ok(())
            })
        }
        "set_pool_element_processors" => {
            let locations = file.get("locations").map(ids).transpose()?;
            let more = processors(world, field(file, "processor_list")?)?;
            let append = bool_or_else(file, "append", true);
            each(world, "template_pools", "worldgen/template_pool", file, "template_pools", |world, pool| {
                for entry in list_of(pool, "elements") {
                    element_processors(world, &mut entry["element"], locations.as_deref(), &more, append)?;
                }
                Ok(())
            })
        }
        "set_pool_aliases" => {
            let more = array(file, "pool_aliases")?.clone();
            let append = bool_or_else(file, "append", true);
            each(world, "structures", "worldgen/structure", file, "structures", |world, structure| {
                // A delegate that is a name stands for a structure of its own, which others may use too.
                let delegate = (is_delegating(structure)).then(|| structure["delegate"].clone());
                if let Some(Value::String(name)) = delegate {
                    if let Some(structure) = world.registry("structures").change(&full(&name)) {
                        pool_aliases(structure, &more, append);
                    }
                } else {
                    let structure = if delegate.is_some() { &mut structure["delegate"] } else { structure };
                    pool_aliases(structure, &more, append);
                }
                Ok(())
            })
        }
        "set_structure_spawn_condition" => {
            let condition = field(file, "spawn_condition")?.clone();
            let append = bool_or_else(file, "append", true);
            each(world, "structures", "worldgen/structure", file, "structures", |_, structure| {
                let new = !is_delegating(structure);
                delegating(structure);
                let old = structure.get("spawn_condition").cloned();
                structure["spawn_condition"] = match old {
                    Some(mut old) if append && !new => {
                        if old["type"].as_str().and_then(ours) == Some("all_of") {
                            add(list_of(&mut old, "conditions"), std::slice::from_ref(&condition));
                            old
                        } else {
                            json!({"type": "lithostitched:all_of", "conditions": [old, condition]})
                        }
                    }
                    _ => condition.clone(),
                };
                Ok(())
            })
        }
        "set_structure_attributes" => {
            let more = attributes(field(file, "attributes")?)?;
            let append = bool_or_else(file, "append", true);
            each(world, "structures", "worldgen/structure", file, "structures", |_, structure| {
                delegating(structure);
                set_attributes(structure, &more, append);
                Ok(())
            })
        }
        "set_dimension_attributes" => {
            let more = attributes(field(file, "attributes")?)?;
            let append = bool_or_else(file, "append", true);
            each(world, "dimension_types", "dimension_type", file, "dimension_types", |_, dimension| {
                set_attributes(dimension, &more, append);
                Ok(())
            })
        }
        "set_biome_attributes" => {
            let more = attributes(field(file, "attributes")?)?;
            let append = bool_or_else(file, "append", true);
            each(world, "biomes", "worldgen/biome", file, "biomes", |_, biome| {
                set_attributes(biome, &more, append);
                Ok(())
            })
        }
        "set_biome_timeline" => {
            let timeline = Value::String(id(file, "timeline")?);
            let append = bool_or_else(file, "append", true);
            each(world, "biomes", "worldgen/biome", file, "biomes", |_, biome| {
                let list = list_of(biome, "lithostitched:timelines");
                if !append {
                    list.clear();
                }
                list.push(timeline.clone());
                Ok(())
            })
        }
        "set_timeline_tracks" => {
            // The original adds to what is there, whatever `append` says.
            let more = attributes(field(file, "tracks")?)?;
            each(world, "timelines", "timeline", file, "timelines", |_, timeline| {
                merge(timeline, "tracks", &more);
                Ok(())
            })
        }
        "set_tree_decorators" => {
            let more = array(file, "decorators")?.clone();
            let append = bool_or_else(file, "append", true);
            each(world, "features", "worldgen/feature", file, "features", |_, feature| {
                if feature["type"].as_str().map(full).as_deref() == Some("minecraft:tree") {
                    let list = list_of(feature, "decorators");
                    if !append {
                        list.clear();
                    }
                    add(list, &more);
                }
                Ok(())
            })
        }
        "stack_feature" => {
            let stacked = field(file, "stacked_feature")?.clone();
            let how = file.get("placement_type").and_then(Value::as_str);
            let how = how
                .filter(|how| ["never_cancel", "cancel_on_failure", "cancel_on_success"].contains(how))
                .unwrap_or("cancel_on_failure");
            each(world, "features", "worldgen/feature", file, "base_features", |_, feature| {
                let base = feature.take();
                *feature = json!({
                    "type": "lithostitched:composite",
                    "features": [{"feature": base, "placement": []}, stacked],
                    "placement_type": how,
                });
                Ok(())
            })
        }
        "wrap_density_function" => density::wrap(world, file),
        // Read somewhere else: `surface_rules`, `density::wrap_router`, `biomes`.
        "add_surface_rule" | "wrap_noise_router" => Ok(()),
        "add_biome_spawns" | "add_features" | "add_spawn_costs" | "remove_biome_spawns" | "remove_features"
        | "replace_climate" | "replace_effects" => Ok(()),
        "no_op" | "internal/compile_raw_templates" | "internal/rereference_noise_settings" => Ok(()),
        other => match crate::api::modifier_kind(other) {
            Some(theirs) => theirs(world, file),
            None => Err(format!("Unknown modifier lithostitched:{other}")),
        },
    }
}

/// Runs `change` on each entry the target under `key` stands for.
fn each(
    world: &mut World,
    kind: &str,
    folder: &str,
    file: &Value,
    key: &str,
    mut change: impl FnMut(&mut World, &mut Value) -> Read<()>,
) -> Read<()> {
    for id in target::ids(world, kind, folder, field(file, key)?)? {
        let Some(mut entry) = world.registry(kind).get(&id).cloned() else {
            continue;
        };
        change(world, &mut entry)?;
        world.registry(kind).set(&id, entry);
    }
    Ok(())
}

/// The list under `key`, made if it isn't there.
pub fn list_of<'a>(value: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    // A processor list may be written as only its list.
    if value.is_array() {
        return value.as_array_mut().expect("it is one");
    }
    if !value[key].is_array() {
        value[key] = Value::Array(Vec::new());
    }
    value[key].as_array_mut().expect("made just now")
}

fn add(list: &mut Vec<Value>, more: &[Value]) {
    list.extend(more.iter().cloned());
}

/// The processors of a list: its id, `{"processors": [..]}` or the list itself.
fn processors(world: &mut World, value: &Value) -> Read<Vec<Value>> {
    match value {
        Value::Array(list) => Ok(list.clone()),
        Value::Object(_) => Ok(array(value, "processors")?.clone()),
        Value::String(name) => {
            let list = world
                .get("processor_lists", name)
                .cloned()
                .ok_or_else(|| format!("Unknown processor list {name}"))?;
            processors(world, &list)
        }
        _ => Err(format!("Not a processor list: {value}")),
    }
}

fn element_processors(
    world: &mut World,
    element: &mut Value,
    locations: Option<&[String]>,
    more: &[Value],
    append: bool,
) -> Read<()> {
    let kind = element["element_type"].as_str().map(full).unwrap_or_default();
    match kind.as_str() {
        "minecraft:single_pool_element" | "minecraft:legacy_single_pool_element" => {
            let here = element["location"].as_str().map(full);
            if locations.is_none_or(|all| here.is_some_and(|here| all.contains(&here))) {
                let old = element.get("processors").cloned().unwrap_or_else(|| json!([]));
                let mut list = if append { processors(world, &old)? } else { Vec::new() };
                add(&mut list, more);
                element["processors"] = json!({"processors": list});
            }
        }
        "lithostitched:delegating" | "lithostitched:limited" | "lithostitched:guaranteed" => {
            element_processors(world, &mut element["delegate"], locations, more, append)?;
        }
        "minecraft:list_pool_element" => {
            for child in list_of(element, "elements") {
                element_processors(world, child, locations, more, append)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn pool_aliases(structure: &mut Value, more: &[Value], append: bool) {
    let kind = structure["type"].as_str().map(full);
    if matches!(kind.as_deref(), Some("minecraft:jigsaw" | "lithostitched:jigsaw")) {
        let list = list_of(structure, "pool_aliases");
        if !append {
            list.clear();
        }
        add(list, more);
    }
}

fn is_delegating(structure: &Value) -> bool {
    structure["type"] == "lithostitched:delegating"
}

/// Puts a structure inside one that can carry a condition and attributes.
fn delegating(structure: &mut Value) {
    if !is_delegating(structure) {
        let delegate = structure.take();
        *structure = json!({"type": "lithostitched:delegating", "delegate": delegate});
    }
}

/// Attributes by their whole ids.
pub fn attributes(value: &Value) -> Read<Map<String, Value>> {
    let map = value.as_object().ok_or_else(|| format!("Not a set of attributes: {value}"))?;
    Ok(map.iter().map(|(name, value)| (full(name), value.clone())).collect())
}

fn merge(entry: &mut Value, key: &str, more: &Map<String, Value>) {
    let mut all = attributes(&entry[key]).unwrap_or_default();
    all.extend(more.iter().map(|(name, value)| (name.clone(), value.clone())));
    entry[key] = Value::Object(all);
}

pub fn set_attributes(entry: &mut Value, more: &Map<String, Value>, append: bool) {
    if !append {
        entry["attributes"] = json!({});
    }
    merge(entry, "attributes", more);
}

/// Surface rules other mods add to a dimension: before its own, or after.
fn surface_rules(world: &mut World, sorted: &[Modifier], dimension: &str, settings: &str) {
    let here = |modifier: &&Modifier| {
        modifier.kind == "add_surface_rule"
            && one_or_more(&modifier.file["levels"]).iter().filter_map(Value::as_str).any(|level| full(level) == dimension)
    };
    let mut before = Vec::new();
    let mut after = Vec::new();
    for modifier in sorted.iter().filter(here) {
        match (modifier.file.get("surface_rule"), modifier.file["injection_type"].as_str()) {
            (Some(rule), Some("append")) => after.push(crate::surface::added(&modifier.id, rule)),
            (Some(rule), _) => before.push(crate::surface::added(&modifier.id, rule)),
            (None, _) => world.note(format!("Couldn't apply modifier {}: No key surface_rule", modifier.id)),
        }
    }
    if before.is_empty() && after.is_empty() {
        return;
    }
    let count = before.len() + after.len();
    world.debug(|| format!("Applied {count} surface rule additions for '{dimension}' dimension"));
    if let Some(settings) = world.registry("settings").change(settings) {
        // What 26.1.2 calls the surface rule.
        let original = settings["material_rule"].take();
        before.push(original);
        before.extend(after);
        settings["material_rule"] = json!({"type": "minecraft:sequence", "sequence": before});
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::world;

    fn run(world: &mut World, files: &[(&str, Value)]) {
        let files = files.iter().map(|(id, file)| (id.to_string(), file.clone())).collect();
        let modifiers = listed(world, files, Vec::new());
        let dimensions = [("minecraft:overworld".to_owned(), "minecraft:overworld".to_owned())];
        apply(world, &modifiers, &dimensions);
    }

    #[test]
    fn priority_then_javas_order() {
        let mut world = World::default();
        let file = |priority: i32| json!({"type": "lithostitched:add_surface_rule", "priority": priority});
        let files = vec![
            ("a:b".to_owned(), file(5)),
            ("a:c".to_owned(), file(1)),
            ("a:n".to_owned(), json!({"type": "lithostitched:no_op"})),
            ("a:r".to_owned(), json!({"type": "lithostitched:remove_features"})),
            ("a:x".to_owned(), json!({"type": "lithostitched:unheard_of"})),
            ("a:y".to_owned(), json!({"type": "other:thing"})),
        ];
        let code = vec![("a:b".to_owned(), file(7)), ("a:d".to_owned(), file(1000))];
        let sorted = by_priority(&listed(&mut world, files, code));
        let ids: Vec<(&str, i32)> = sorted.iter().map(|m| (m.id.as_str(), m.priority)).collect();
        assert_eq!(ids, [("a:n", 0), ("a:c", 1), ("a:b", 5), ("a:d", 1000), ("a:x", 1000), ("a:r", 2000)]);
        assert_eq!(world.notes.len(), 1);
    }

    #[test]
    fn a_file_whose_predicate_says_no_is_skipped() {
        let mut world = World::default();
        let off = json!({"type": "lithostitched:no_op", "predicate": {"type": "lithostitched:loader", "loader": "fabric"}});
        assert!(listed(&mut world, vec![("a:a".into(), off)], Vec::new()).is_empty());
    }

    #[test]
    fn structure_sets() {
        let mut world = world(&[("structure_sets", "a:set", json!({"structures": [{"structure": "a:one", "weight": 1}, {"structure": "a:two", "weight": 1}], "placement": {}}))]);
        run(&mut world, &[
            ("a:add", json!({"type": "lithostitched:add_structure_set_entries", "structure_sets": "a:set", "entries": [{"structure": "a:three", "weight": 4}]})),
            ("a:gone", json!({"type": "lithostitched:remove_structure_set_entries", "structure_sets": ["a:set"], "structures": ["a:one", "a:three"]})),
        ]);
        // Taking away comes after adding, whatever the names are.
        assert_eq!(world.get("structure_sets", "a:set").unwrap()["structures"], json!([{"structure": "a:two", "weight": 1}]));
    }

    #[test]
    fn pools_and_their_processors() {
        let single = |name: &str| json!({"element_type": "minecraft:single_pool_element", "location": name, "processors": "a:list", "projection": "rigid"});
        let mut world = world(&[
            ("processor_lists", "a:list", json!({"processors": [{"processor_type": "a:old"}]})),
            ("template_pools", "a:pool", json!({"fallback": "minecraft:empty", "elements": [{"weight": 1, "element": single("a:house")}, {"weight": 1, "element": {"element_type": "lithostitched:limited", "delegate": single("a:barn")}}]})),
        ]);
        run(&mut world, &[
            ("a:a", json!({"type": "lithostitched:add_template_pool_elements", "template_pools": "a:pool", "priority": 1, "elements": [{"weight": 2, "element": single("a:shed")}]})),
            ("a:b", json!({"type": "lithostitched:set_pool_element_processors", "template_pools": "a:pool", "locations": "a:barn", "processor_list": {"processors": [{"processor_type": "a:new"}]}})),
            ("a:c", json!({"type": "lithostitched:set_pool_element_processors", "template_pools": "a:pool", "locations": ["a:shed"], "processor_list": [{"processor_type": "a:new"}], "append": false})),
            ("a:d", json!({"type": "lithostitched:add_processor_list_processors", "processor_lists": "a:list", "priority": 3000, "processors": [{"processor_type": "a:late"}]})),
        ]);
        let pool = world.get("template_pools", "a:pool").unwrap().clone();
        let elements = pool["elements"].as_array().unwrap();
        assert_eq!(elements.len(), 3);
        assert_eq!(elements[0]["element"]["processors"], "a:list");
        assert_eq!(elements[1]["element"]["delegate"]["processors"], json!({"processors": [{"processor_type": "a:old"}, {"processor_type": "a:new"}]}));
        assert_eq!(elements[2]["element"]["processors"], json!({"processors": [{"processor_type": "a:new"}]}));
        assert_eq!(world.get("processor_lists", "a:list").unwrap()["processors"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn structures_get_a_shell_for_conditions_and_attributes() {
        let mut world = world(&[("structures", "a:s", json!({"type": "minecraft:jigsaw", "biomes": "#a:b", "pool_aliases": [1]}))]);
        let condition = |n: i32| json!({"type": "lithostitched:grid", "n": n});
        let with = |n: i32| json!({"type": "lithostitched:set_structure_spawn_condition", "structures": "a:s", "priority": n, "spawn_condition": condition(n)});
        run(&mut world, &[
            ("a:a", with(1)), ("a:b", with(2)), ("a:c", with(3)),
            ("a:d", json!({"type": "lithostitched:set_structure_attributes", "structures": "a:s", "attributes": {"visual/fog_color": "#ffffff"}})),
            ("a:e", json!({"type": "lithostitched:set_pool_aliases", "structures": "a:s", "pool_aliases": [2], "priority": 5000})),
        ]);
        let structure = world.get("structures", "a:s").unwrap();
        assert_eq!(structure["type"], "lithostitched:delegating");
        assert_eq!(structure["spawn_condition"], json!({"type": "lithostitched:all_of", "conditions": [condition(1), condition(2), condition(3)]}));
        assert_eq!(structure["attributes"], json!({"minecraft:visual/fog_color": "#ffffff"}));
        assert_eq!(structure["delegate"]["pool_aliases"], json!([1, 2]));
    }

    #[test]
    fn features() {
        let mut world = world(&[
            ("features", "a:tree", json!({"type": "minecraft:tree", "decorators": [1]})),
            ("features", "a:ore", json!({"type": "minecraft:ore"})),
        ]);
        run(&mut world, &[
            ("a:a", json!({"type": "lithostitched:set_tree_decorators", "features": ["a:tree", "a:ore"], "decorators": [2]})),
            ("a:b", json!({"type": "lithostitched:stack_feature", "base_features": "a:ore", "stacked_feature": "a:more", "placement_type": "nonsense"})),
        ]);
        assert_eq!(world.get("features", "a:tree").unwrap()["decorators"], json!([1, 2]));
        assert_eq!(world.get("features", "a:ore").unwrap(), &json!({"type": "lithostitched:composite", "placement_type": "cancel_on_failure", "features": [{"feature": {"type": "minecraft:ore"}, "placement": []}, "a:more"]}));
    }

    #[test]
    fn surface_rules_go_around_the_dimensions_own() {
        let mut world = world(&[("settings", "minecraft:overworld", json!({"material_rule": {"n": 0}}))]);
        let rule = |n: i32, how: &str| json!({"type": "lithostitched:add_surface_rule", "levels": ["overworld"], "priority": n, "injection_type": how, "surface_rule": {"n": n}});
        run(&mut world, &[("a:a", rule(2, "prepend")), ("a:b", rule(1, "prepend")), ("a:c", rule(3, "append")), ("a:d", json!({"type": "lithostitched:add_surface_rule", "levels": ["the_end"], "surface_rule": {"n": 9}}))]);
        let rules = world.get("settings", "minecraft:overworld").unwrap()["material_rule"]["sequence"].as_array().unwrap();
        let numbers: Vec<&Value> = rules.iter().map(|rule| rule.get("rule").unwrap_or(rule)).collect();
        assert_eq!(numbers, [&json!({"n": 1}), &json!({"n": 2}), &json!({"n": 0}), &json!({"n": 3})]);
    }

    #[test]
    fn attributes_replace_or_add() {
        let mut world = world(&[("biomes", "a:b", json!({"attributes": {"minecraft:x": 1, "y": 2}}))]);
        run(&mut world, &[("a:a", json!({"type": "lithostitched:set_biome_attributes", "biomes": "a:b", "attributes": {"x": 5}}))]);
        assert_eq!(world.get("biomes", "a:b").unwrap()["attributes"], json!({"minecraft:x": 5, "minecraft:y": 2}));
        run(&mut world, &[("a:a", json!({"type": "lithostitched:set_biome_attributes", "biomes": "a:b", "append": false, "attributes": {"z": 5}}))]);
        assert_eq!(world.get("biomes", "a:b").unwrap()["attributes"], json!({"minecraft:z": 5}));
    }
}
