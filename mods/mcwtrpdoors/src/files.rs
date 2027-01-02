// The same in each of Macaw's mods: change tools/macaw/shared, then run tools/macaw/generate.py.
//! What must hold in the files that `generate.py` writes. The first three were once wrong in an original (PORT.md).
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MOD: &str = "mcwtrpdoors";

/// Every JSON file below this folder of the mod, with its name.
fn every(folder: &str) -> Vec<(String, Value)> {
    fn collect(folder: &Path, into: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { collect(&path, into) } else { into.push(path) }
        }
    }
    let mut paths = Vec::new();
    collect(&Path::new(env!("CARGO_MANIFEST_DIR")).join(folder), &mut paths);
    let read = |path: PathBuf| {
        let text = std::fs::read_to_string(&path).unwrap();
        let value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        (path.file_stem().unwrap().to_str().unwrap().to_owned(), value)
    };
    paths.into_iter().filter(|path| path.extension().is_some_and(|end| end == "json")).map(read).collect()
}

/// Every text with this key, however deep.
fn texts(value: &Value, key: &str, into: &mut BTreeSet<String>) {
    match value {
        Value::Object(all) => all.iter().for_each(|(name, one)| match one {
            Value::String(text) if name == key => drop(into.insert(text.clone())),
            _ => texts(one, key, into),
        }),
        Value::Array(all) => all.iter().for_each(|one| texts(one, key, into)),
        _ => {}
    }
}

#[test]
fn every_block_drops_itself() {
    for (name, table) in every(&format!("data/{MOD}/loot_table/blocks")) {
        let mut dropped = BTreeSet::new();
        texts(&table, "name", &mut dropped);
        assert_eq!(dropped, [format!("{MOD}:{name}")].into(), "{name}");
    }
}

#[test]
fn every_recipe_shows_up_in_the_recipe_book() {
    let shown: BTreeSet<String> = every(&format!("data/{MOD}/advancement"))
        .iter()
        .flat_map(|(_, one)| one["rewards"]["recipes"].as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_owned()))
        .collect();
    // A stonecutter shows all its recipes by itself.
    let crafted = |one: &(String, Value)| one.1["type"] != "minecraft:stonecutting";
    for (name, _) in every(&format!("data/{MOD}/recipe")).into_iter().filter(crafted) {
        assert!(shown.contains(&format!("{MOD}:{name}")), "{name}");
    }
}

#[test]
fn every_language_can_be_read_and_everything_has_an_english_name() {
    let languages = every(&format!("assets/{MOD}/lang"));
    let (_, english) = languages.iter().find(|(name, _)| name == "en_us").unwrap();
    for (_, text) in crate::names::TOLD {
        assert!(english[text].is_string(), "{text}");
    }
    for (_, tab) in every(&format!("data/{MOD}/horizon/creative_tab")) {
        for item in tab["items"].as_array().unwrap() {
            let key = format!("item.{}", item.as_str().unwrap().replace(':', "."));
            assert!(english[&key].is_string(), "{key}");
        }
    }
}
