//! What a world is made from, as JSON: the entries of the game, of the mods and of the world's data packs, their tags, and
//! this mod's own files. The rules in this crate read and change it here; `src/game/` fills it and hands the result to the
//! game.
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::json::full;

/// One kind of entry, such as the biomes. Text is only read once somebody asks for it.
#[derive(Clone, Default)]
pub struct Registry {
    text: BTreeMap<String, String>,
    read: BTreeMap<String, Value>,
    changed: BTreeSet<String>,
}

impl Registry {
    pub fn ids(&self) -> Vec<String> {
        let mut ids: BTreeSet<&String> = self.text.keys().collect();
        ids.extend(self.read.keys());
        ids.into_iter().cloned().collect()
    }

    pub fn has(&self, id: &str) -> bool {
        self.read.contains_key(id) || self.text.contains_key(id)
    }

    /// An entry before anything here changes it.
    pub fn put_text(&mut self, id: &str, text: String) {
        self.read.remove(id);
        self.text.insert(id.to_owned(), text);
    }

    pub fn get(&mut self, id: &str) -> Option<&Value> {
        if !self.read.contains_key(id) {
            let value = serde_json::from_str(self.text.get(id)?).ok()?;
            self.read.insert(id.to_owned(), value);
        }
        self.read.get(id)
    }

    /// An entry, read anew where nothing read it before.
    pub fn read_only(&self, id: &str) -> Option<Value> {
        self.read.get(id).cloned().or_else(|| serde_json::from_str(self.text.get(id)?).ok())
    }

    /// Every entry as text.
    pub fn texts(&self) -> BTreeMap<String, String> {
        let mut texts = self.text.clone();
        texts.extend(self.read.iter().map(|(id, value)| (id.clone(), value.to_string())));
        texts
    }

    /// Whether the entry's text holds `needle`, without reading it as JSON.
    pub fn mentions(&self, id: &str, needle: &str) -> bool {
        match self.read.get(id) {
            Some(value) => value.to_string().contains(needle),
            None => self.text.get(id).is_some_and(|text| text.contains(needle)),
        }
    }

    pub fn change(&mut self, id: &str) -> Option<&mut Value> {
        self.get(id)?;
        self.changed.insert(id.to_owned());
        self.read.get_mut(id)
    }

    /// The entries that are different now.
    pub fn changed(&self) -> Vec<String> {
        self.changed.iter().cloned().collect()
    }

    pub fn set(&mut self, id: &str, value: Value) {
        self.changed.insert(id.to_owned());
        self.read.insert(id.to_owned(), value);
    }
}

/// The folder of a kind of entry, as the game names it, and the name of the collection the game keeps it in.
pub const KINDS: [(&str, &str); 18] = [
    ("dimension", "dimensions"),
    ("dimension_type", "dimension_types"),
    ("timeline", "timelines"),
    ("worldgen/biome", "biomes"),
    ("worldgen/block_state_provider", "state_providers"),
    ("worldgen/carver", "carvers"),
    ("worldgen/feature", "features"),
    ("worldgen/density_function", "densities"),
    ("worldgen/material_condition", "conditions"),
    ("worldgen/material_rule", "rules"),
    ("worldgen/multi_noise_biome_source_parameter_list", "multi_noise_biome_source_parameter_lists"),
    ("worldgen/noise", "noises"),
    ("worldgen/noise_settings", "settings"),
    ("worldgen/placed_feature", "placed_features"),
    ("worldgen/processor_list", "processor_lists"),
    ("worldgen/structure", "structures"),
    ("worldgen/structure_set", "structure_sets"),
    ("worldgen/template_pool", "template_pools"),
];

#[derive(Clone, Default)]
pub struct World {
    pub registries: BTreeMap<String, Registry>,
    /// Kind of entry, then the tag's id, then what the files say, the lowest first.
    pub(crate) tags: BTreeMap<String, BTreeMap<String, Vec<Value>>>,
    /// The ids of the mods that are there.
    pub mods: BTreeSet<String>,
    /// The number of the game's data format.
    pub format: i32,
    /// `None` where no world has been chosen yet, such as while its settings are being picked.
    pub seed: Option<i64>,
    /// Whether the rules being written are for a dimension with the old kind of dice.
    pub old_dice: bool,
    /// `breaks_seed_parity` of the settings.
    pub breaks_parity: bool,
    /// The layers of the kinds of badlands, by the name of their rule.
    pub layers: BTreeMap<String, Vec<Value>>,
    /// The density functions some modifier wraps.
    pub wrapped: BTreeSet<String>,
    /// Pickers with a name that go into what names them, as `compile.rs` found them.
    pub odd: BTreeMap<String, Value>,
    /// The names of the properties of each block that has any.
    pub properties: BTreeMap<String, Vec<String>>,
    /// Under which the pieces that run while land is made find this world again.
    pub key: String,
    pub notes: Vec<String>,
}

impl World {
    pub fn registry(&mut self, kind: &str) -> &mut Registry {
        self.registries.entry(kind.to_owned()).or_default()
    }

    /// Whether there is an entry with this id in a collection, such as `biomes`.
    pub fn has(&self, kind: &str, id: &str) -> bool {
        self.registries.get(kind).is_some_and(|registry| registry.has(&full(id)))
    }

    pub fn get(&mut self, kind: &str, id: &str) -> Option<&Value> {
        self.registry(kind).get(&full(id))
    }

    pub fn add_tag(&mut self, kind: &str, id: &str, file: Value) {
        self.tags
            .entry(kind.to_owned())
            .or_default()
            .entry(id.to_owned())
            .or_default()
            .push(file);
    }

    pub fn has_tag(&self, kind: &str, id: &str) -> bool {
        self.tags.get(kind).is_some_and(|tags| tags.contains_key(id))
    }

    /// The names of all tags of a kind.
    pub fn tag_names(&self, kind: &str) -> Vec<String> {
        self.tags.get(kind).into_iter().flat_map(|tags| tags.keys().cloned()).collect()
    }

    /// Everything in a tag, in the order of its files. A tag nobody made is empty.
    pub fn tag(&self, kind: &str, id: &str) -> Vec<String> {
        let mut found = Vec::new();
        self.collect(kind, id, &mut found, &mut Vec::new());
        found
    }

    fn collect(&self, kind: &str, id: &str, found: &mut Vec<String>, open: &mut Vec<String>) {
        let Some(files) = self.tags.get(kind).and_then(|tags| tags.get(id)) else {
            return;
        };
        if open.iter().any(|other| other == id) {
            return;
        }
        open.push(id.to_owned());
        let first = files
            .iter()
            .rposition(|file| file["replace"].as_bool() == Some(true))
            .unwrap_or(0);
        for file in &files[first..] {
            for value in file["values"].as_array().into_iter().flatten() {
                let name = value.as_str().or_else(|| value["id"].as_str()).unwrap_or_default();
                match name.strip_prefix('#') {
                    Some(tag) => self.collect(kind, &full(tag), found, open),
                    None => {
                        let name = full(name);
                        if !name.is_empty() && !found.contains(&name) {
                            found.push(name);
                        }
                    }
                }
            }
            for gone in file["remove"].as_array().into_iter().flatten() {
                let name = gone.as_str().or_else(|| gone["id"].as_str()).unwrap_or_default();
                match name.strip_prefix('#') {
                    Some(tag) => {
                        let gone = self.tag(kind, &full(tag));
                        found.retain(|id| !gone.contains(id));
                    }
                    None => found.retain(|id| *id != full(name)),
                }
            }
        }
        open.pop();
    }

    /// The ids a list of entries names: an id, a tag, or a list of ids.
    pub fn holders(&self, kind: &str, value: &Value) -> Result<Vec<String>, String> {
        match value {
            Value::String(name) => match name.strip_prefix('#') {
                Some(tag) if self.has_tag(kind, &full(tag)) => Ok(self.tag(kind, &full(tag))),
                Some(tag) => Err(format!("Missing tag: '{}' in '{kind}'", full(tag))),
                None => Ok(vec![full(name)]),
            },
            Value::Array(_) => crate::json::ids(value),
            _ => Err(format!("Not a set of entries: {value}")),
        }
    }

    pub fn block_has(&self, block: &str, property: &str) -> bool {
        self.properties.get(&full(block)).is_some_and(|names| names.iter().any(|name| name == property))
    }

    pub fn note(&mut self, text: String) {
        self.notes.push(text);
    }

    /// What the original only says with `log_debug_messages` on.
    pub fn debug(&mut self, text: impl FnOnce() -> String) {
        if crate::settings::now().log_debug_messages {
            self.notes.push(text());
        }
    }

    /// Every entry something here changed or added: kind, id and text.
    pub fn changes(&self) -> Vec<(&str, &str, String)> {
        let mut changes = Vec::new();
        for (kind, registry) in &self.registries {
            for id in &registry.changed {
                if let Some(value) = registry.read.get(id) {
                    changes.push((kind.as_str(), id.as_str(), value.to_string()));
                }
            }
        }
        changes
    }
}

#[cfg(test)]
pub mod tests {
    use serde_json::json;

    use super::*;

    /// A world with these entries: kind, id, JSON.
    pub fn world(entries: &[(&str, &str, Value)]) -> World {
        let mut world = World { format: 129, breaks_parity: true, ..World::default() };
        for (kind, id, value) in entries {
            world.registry(kind).put_text(id, value.to_string());
        }
        world
    }

    #[test]
    fn tags_hold_other_tags_and_can_start_over() {
        let mut world = World::default();
        world.add_tag("worldgen/biome", "a:b", json!({"values": ["plains", {"id": "#a:c", "required": false}]}));
        world.add_tag("worldgen/biome", "a:c", json!({"values": ["a:x", "#a:b"]}));
        assert_eq!(world.tag("worldgen/biome", "a:b"), ["minecraft:plains", "a:x"]);
        world.add_tag("worldgen/biome", "a:b", json!({"replace": true, "values": ["a:y"], "remove": []}));
        assert_eq!(world.tag("worldgen/biome", "a:b"), ["a:y"]);
        assert!(world.holders("worldgen/biome", &json!("#a:nothing")).is_err());
    }

    #[test]
    fn only_what_changed_is_handed_back() {
        let mut world = world(&[("k", "a:a", json!({"n": 1})), ("k", "a:b", json!({"n": 2}))]);
        world.get("k", "a:a").unwrap();
        world.registry("k").change("a:b").unwrap()["n"] = json!(3);
        assert_eq!(world.changes(), [("k", "a:b", r#"{"n":3}"#.to_owned())]);
    }
}
