//! Looks that a data pack writes in a loot table, a recipe, an item modifier and the like. The original reads them when the file loads.
//! At a start it can't yet, and loses those files until a `/reload`. Here they are always read: the pack owner wanted it (map, D106).

use mod_api::serde_json::{self, Value, json};

/// What a file is worth: None when it stays as it is, and an error when a look in it can't be read. The original refuses such a file.
/// `is_item` knows the game's items.
pub fn file(bytes: &[u8], is_item: &dyn Fn(&str) -> bool) -> Option<Result<Vec<u8>, ()>> {
    if !str::from_utf8(bytes).is_ok_and(|text| text.contains(crate::LOOK)) {
        return None;
    }
    let mut json = serde_json::from_slice(bytes).ok()?;
    if !has_a_look(&json) {
        return None;
    }
    Some(if tidy(&mut json, is_item) { Ok(serde_json::to_vec(&json).expect("it was JSON")) } else { Err(()) })
}

fn has_a_look(json: &Value) -> bool {
    match json {
        Value::Object(map) => {
            let mut inside = map.iter().filter(|(key, _)| !is_own_data(key));
            inside.any(|(key, value)| key == crate::LOOK || has_a_look(value))
        }
        Value::Array(list) => list.iter().any(has_a_look),
        _ => false,
    }
}

/// What a data pack keeps there is its own, whatever it looks like.
fn is_own_data(key: &str) -> bool {
    matches!(key, "minecraft:custom_data" | "custom_data")
}

/// Puts every look right. False when one of them can't be: then the original refuses all of it.
pub fn tidy(table: &mut Value, is_item: &dyn Fn(&str) -> bool) -> bool {
    match table {
        Value::Object(map) => map.iter_mut().all(|(key, value)| match &**key {
            key if is_own_data(key) => true,
            crate::LOOK => one_item(value, is_item) && tidy(value, is_item),
            _ => tidy(value, is_item),
        }),
        Value::Array(list) => list.iter_mut().all(|value| tidy(value, is_item)),
        _ => true,
    }
}

fn one_item(look: &mut Value, is_item: &dyn Fn(&str) -> bool) -> bool {
    let Some(Value::Object(item)) = look.get_mut("itemStack") else { return false };
    // A number that can't be is 1: `ItemStack.CODEC`.
    let count = item.get("count").and_then(Value::as_f64).map(|count| count as i32);
    item.insert("count".into(), json!(count.filter(|count| (1..=99).contains(count)).unwrap_or(1)));
    let Some(id) = item.get("id").and_then(Value::as_str) else { return false };
    let id = if id.contains(':') { id.to_owned() } else { format!("minecraft:{id}") };
    id != "minecraft:air" && is_item(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tidied(look: Value) -> (bool, Value) {
        let mut table = json!({"pools": [{"entries": [{"functions": [{"components": {"transmog:appearance_item": look}}]}]}]});
        let whole = tidy(&mut table, &|id| id == "minecraft:bone");
        (whole, table["pools"][0]["entries"][0]["functions"][0]["components"][crate::LOOK].take())
    }

    #[test]
    fn a_look_in_a_loot_table_is_one_whole_item() {
        let bone = |count: i32| json!({"itemStack": {"id": "minecraft:bone", "count": count}});
        assert_eq!(tidied(json!({"itemStack": {"id": "minecraft:bone"}})), (true, bone(1)));
        assert_eq!(tidied(bone(0)), (true, bone(1)));
        assert_eq!(tidied(bone(100)), (true, bone(1)));
        assert_eq!(tidied(bone(3)), (true, bone(3)));
        assert!(tidied(json!({"itemStack": {"id": "bone"}})).0);
        assert!(!tidied(json!({"itemStack": {"id": "minecraft:nothing_like_it"}})).0);
        assert!(!tidied(json!({})).0);
        assert!(!tidied(json!(5)).0);
    }

    #[test]
    fn a_data_packs_own_data_stays() {
        let mut table = json!({"minecraft:custom_data": {"transmog:appearance_item": 5}});
        assert!(tidy(&mut table, &|_| false));
        assert_eq!(table, json!({"minecraft:custom_data": {"transmog:appearance_item": 5}}));
        assert_eq!(file(table.to_string().as_bytes(), &|_| false), None);
    }
}
