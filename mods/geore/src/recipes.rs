//! Furnace recipes whose result is a tag: they give the tag's first item.
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

/// Where our own recipe files name the tag. Horizon checks that a mod's recipes name an item that exists, so their
/// `result` is a stand-in until then.
const TAG: &str = "geore:result_tag";

/// Written into the furnace recipes among them. The original lists those in the blast furnace's part of the recipe book.
/// A server doesn't send this to its players, only what a recipe takes and gives. So their ingredient also names its first
/// item twice, which changes nothing else, and tells the player's game which ones they are.
const IN_BLAST_BOOK: &str = "geore:in_blast_furnace_book";

/// The advancements that unlock our recipes.
const UNLOCKS: &str = "advancement/geore:recipes/";
/// How the original's name the tag that must have something in it. Horizon can't tell that for an advancement, and says so
/// in its log, so ours name it under `NEEDS`.
const CONDITIONS: &str = "neoforge:conditions";
const NEEDS: &str = "geore:needs_tag";

/// The items of every tag, in the tag's order.
type Tags = HashMap<String, Vec<String>>;

/// The folder with every mod's prepared files, which is one for the whole game.
static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The furnace recipes with `IN_BLAST_BOOK`, by name.
static BLAST_BOOK: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Whether the recipe book lists the furnace recipe called `id` under the blast furnace.
pub fn in_blast_book(id: &str) -> bool {
    BLAST_BOOK.lock().unwrap_or_else(PoisonError::into_inner).contains(id)
}

pub fn keep_folder(folder: &Path) {
    *FOLDER.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder.to_owned());
}
pub fn folder() -> Option<PathBuf> {
    FOLDER.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Gives every such recipe in a world's data files its real result, and leaves out the advancements that unlock the
/// ones whose tag is empty. Horizon leaves out the recipes itself, but can't tell for an advancement. The files have names
/// like `recipe/geore:tin_from_smelting_tin_shard`.
pub fn fill_in(files: &mut Vec<(String, Vec<Vec<u8>>)>, tags: &Tags) {
    files.retain_mut(|(path, versions)| {
        let ours = path.starts_with(UNLOCKS) && path.contains("_from_");
        // The last version is the one that counts.
        let Some(bytes) = versions.last_mut().filter(|_| ours) else {
            return true;
        };
        match unlocked(bytes, tags) {
            Some(Some(without)) => *bytes = without,
            Some(None) => return false,
            None => {}
        }
        true
    });
    for (path, versions) in files {
        let Some(id) = path.strip_prefix("recipe/") else {
            continue;
        };
        for bytes in versions.iter_mut() {
            if let Some(filled) = filled_in(bytes, tags) {
                *bytes = filled;
            }
        }
        // The last version is the one that counts. It may have been filled in before.
        let in_book = versions.last().is_some_and(|bytes| {
            serde_json::from_slice::<Value>(bytes).is_ok_and(|recipe| recipe.get(IN_BLAST_BOOK).is_some())
        });
        let mut book = BLAST_BOOK.lock().unwrap_or_else(PoisonError::into_inner);
        match in_book {
            true => book.insert(id.to_owned()),
            false => book.remove(id),
        };
    }
}

/// What to do with an advancement that asks, as ours do or as the original's do, for one tag to have something in it: the
/// file without that question, or none at all. Nothing when it asks something else.
fn unlocked(bytes: &[u8], tags: &Tags) -> Option<Option<Vec<u8>>> {
    let mut file: Value = serde_json::from_slice(bytes).ok()?;
    let needs = match file.as_object_mut()?.remove(NEEDS) {
        Some(tag) => tag,
        None => {
            let [condition] = file.get(CONDITIONS)?.as_array()?.as_slice() else {
                return None;
            };
            let inner = condition.get("value")?;
            if condition.get("type")? != "neoforge:not" || inner.get("type")? != "neoforge:tag_empty" {
                return None;
            }
            let tag = inner.get("tag")?.clone();
            file.as_object_mut()?.remove(CONDITIONS);
            tag
        }
    };
    let filled = tags.get(&full(needs.as_str()?)).is_some_and(|items| !items.is_empty());
    Some(if filled { Some(serde_json::to_vec(&file).ok()?) } else { None })
}

/// The recipe with its real result, or nothing when it isn't one of ours.
fn filled_in(bytes: &[u8], tags: &Tags) -> Option<Vec<u8>> {
    if !bytes.windows(6).any(|part| part == b"geore:") {
        return None;
    }
    let mut recipe: Value = serde_json::from_slice(bytes).ok()?;
    let fields = recipe.as_object_mut()?;
    let result = match fields.get("type")?.as_str()? {
        // As the original writes them, which a world's own data pack may do too.
        kind @ ("geore:furnace" | "geore:blasting") => {
            let kind = match kind {
                "geore:furnace" => "minecraft:smelting",
                _ => "minecraft:blasting",
            };
            let result = first(fields.get("result")?, tags);
            fields.insert("type".to_owned(), json!(kind));
            // `cookingtime` is 100 in both when left out; the game's furnace would take 200. Since 26.4 the fuel makes a
            // blast furnace twice as fast, so its recipes say how long a furnace would take.
            let time = fields.get("cookingtime").and_then(Value::as_i64).unwrap_or(100);
            let furnaces = if kind == "minecraft:blasting" { 2 } else { 1 };
            fields.insert("cookingtime".to_owned(), json!(time.saturating_mul(furnaces)));
            result
        }
        _ => {
            let tag = fields.remove(TAG)?;
            tags.get(tag.as_str()?).and_then(|items| items.first()).cloned()
        }
    };
    // The original gives an egg when a tag has nothing in it.
    let result = result.unwrap_or_else(|| "minecraft:egg".to_owned());
    fields.insert("result".to_owned(), json!({ "id": result }));
    if fields.get("type").is_some_and(|kind| kind == "minecraft:smelting") {
        fields.insert(IN_BLAST_BOOK.to_owned(), json!(true));
        if let Some(ingredient) = fields.get("ingredient").and_then(|taken| first_twice(taken, tags)) {
            fields.insert("ingredient".to_owned(), ingredient);
        }
    }
    serde_json::to_vec(&recipe).ok()
}

/// The first item an ingredient names: an item, a `#tag` or a list of items.
fn first(ingredient: &Value, tags: &Tags) -> Option<String> {
    match ingredient {
        Value::String(name) => match name.strip_prefix('#') {
            Some(tag) => tags.get(&full(tag))?.first().cloned(),
            None => Some(full(name)),
        },
        Value::Array(names) => first(names.first()?, tags),
        _ => None,
    }
}

/// An ingredient as a list of items that ends with its first one again.
fn first_twice(ingredient: &Value, tags: &Tags) -> Option<Value> {
    let mut items = match ingredient {
        Value::String(name) => match name.strip_prefix('#') {
            Some(tag) => tags.get(&full(tag))?.iter().map(|item| json!(item)).collect(),
            None => vec![ingredient.clone()],
        },
        Value::Array(items) => items.clone(),
        _ => return None,
    };
    items.push(items.first()?.clone());
    Some(Value::Array(items))
}

fn full(name: &str) -> String {
    match name.contains(':') {
        true => name.to_owned(),
        false => format!("minecraft:{name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags() -> Tags {
        let of = |tag: &str, items: &[&str]| {
            (tag.to_owned(), items.iter().map(|&item| item.to_owned()).collect())
        };
        [of("c:ingots/tin", &["b:tin", "a:tin"]), of("c:ingots/lead", &[])].into()
    }
    fn fill(recipe: Value) -> Value {
        let mut files = vec![("recipe/geore:x".to_owned(), vec![recipe.to_string().into_bytes()])];
        fill_in(&mut files, &tags());
        serde_json::from_slice(&files[0].1[0]).unwrap()
    }

    #[test]
    fn a_recipe_gives_the_first_item_of_its_tag() {
        let ours = fill(json!({"type": "minecraft:smelting", "ingredient": "geore:tin_shard",
            "result": {"id": "geore:tin_shard"}, TAG: "c:ingots/tin", "cookingtime": 200}));
        assert_eq!(
            ours,
            json!({"type": "minecraft:smelting", "ingredient": ["geore:tin_shard", "geore:tin_shard"],
                "result": {"id": "b:tin"}, "cookingtime": 200, IN_BLAST_BOOK: true})
        );
        let empty = fill(json!({"type": "minecraft:smelting", "result": {}, TAG: "c:ingots/lead"}));
        assert_eq!(empty["result"], json!({"id": "minecraft:egg"}));
    }

    #[test]
    fn a_furnace_recipe_says_so_in_its_ingredient_too() {
        let twice = |ingredient: Value| first_twice(&ingredient, &tags());
        assert_eq!(twice(json!("a:b")), Some(json!(["a:b", "a:b"])));
        assert_eq!(twice(json!(["a:b", "a:c"])), Some(json!(["a:b", "a:c", "a:b"])));
        assert_eq!(twice(json!("#c:ingots/tin")), Some(json!(["b:tin", "a:tin", "b:tin"])));
        assert_eq!(twice(json!("#c:ingots/lead")), None);
    }

    #[test]
    fn the_recipe_book_lists_its_furnace_recipes_under_the_blast_furnace() {
        let listed = |name: &str, recipe: Value| {
            let mut files = vec![(format!("recipe/{name}"), vec![recipe.to_string().into_bytes()])];
            fill_in(&mut files, &tags());
            // The game may hand us files we already filled in.
            let once = in_blast_book(name);
            fill_in(&mut files, &tags());
            assert_eq!(in_blast_book(name), once);
            once
        };
        let ours = json!({"type": "minecraft:smelting", TAG: "c:ingots/tin"});
        assert!(listed("geore:book", ours));
        assert!(!listed("geore:other", json!({"type": "minecraft:smelting", "result": {"id": "a:b"}})));
        // A world's data pack puts an ordinary recipe in its place.
        assert!(!listed("geore:book", json!({"type": "minecraft:smelting", "result": {"id": "a:b"}})));
    }

    #[test]
    fn a_data_pack_can_write_them_as_the_original_does() {
        for (result, item) in [
            (json!("#c:ingots/tin"), "b:tin"),
            (json!("#c:ingots/none"), "minecraft:egg"),
            (json!("stone"), "minecraft:stone"),
            (json!(["a:one", "a:two"]), "a:one"),
        ] {
            let filled = fill(json!({"type": "geore:furnace", "result": result}));
            let expected = json!({"type": "minecraft:smelting", "result": {"id": item}, "cookingtime": 100,
                IN_BLAST_BOOK: true});
            assert_eq!(filled, expected);
        }
        for (written, time) in [(json!({}), 200), (json!({"cookingtime": 80}), 160)] {
            let mut recipe = json!({"type": "geore:blasting", "result": "x:y"});
            recipe.as_object_mut().unwrap().extend(written.as_object().unwrap().clone());
            let filled = fill(recipe);
            assert_eq!((&filled["type"], &filled["cookingtime"]), (&json!("minecraft:blasting"), &json!(time)));
            assert_eq!(filled.get(IN_BLAST_BOOK), None);
        }
    }

    #[test]
    fn a_recipe_is_only_unlocked_when_its_tag_has_something() {
        let asks = |tag: &str| {
            let empty = json!({"type": "neoforge:tag_empty", "tag": tag});
            json!({CONDITIONS: [{"type": "neoforge:not", "value": empty}], "parent": "a:b"}).to_string()
        };
        let path = |name: &str| format!("{UNLOCKS}misc/{name}_from_smelting_{name}_shard.json");
        let other = json!({CONDITIONS: [{"type": "neoforge:false"}]}).to_string();
        let mut files = vec![
            (path("tin"), vec![asks("c:ingots/tin").into_bytes()]),
            (path("copper"), vec![json!({NEEDS: "c:ingots/tin", "parent": "a:b"}).to_string().into_bytes()]),
            (path("lead"), vec![asks("c:ingots/lead").into_bytes()]),
            (path("nickel"), vec![json!({NEEDS: "c:ingots/lead"}).to_string().into_bytes()]),
            (path("zinc"), vec![asks("c:ingots/zinc").into_bytes()]),
            (path("other"), vec![asks("c:ingots/lead").into_bytes(), other.clone().into_bytes()]),
        ];
        fill_in(&mut files, &tags());
        let left: Vec<_> = files.iter().map(|(_, versions)| versions.last().unwrap().as_slice()).collect();
        let kept = br#"{"parent":"a:b"}"#.as_slice();
        assert_eq!(left, [kept, kept, other.as_bytes()]);
    }

    #[test]
    fn other_recipes_stay_as_they_are() {
        for text in ["{ \"type\": \"minecraft:smelting\", \"ingredient\": \"geore:tin_shard\" }", "geore: no"] {
            let mut files = vec![("recipe/a:b".to_owned(), vec![text.as_bytes().to_vec()])];
            fill_in(&mut files, &tags());
            assert_eq!(files[0].1[0], text.as_bytes());
        }
    }
}
