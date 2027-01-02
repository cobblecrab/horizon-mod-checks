//! Reading JSON the way the original's codecs do.
use serde_json::Value;

pub type Read<T> = Result<T, String>;

/// An id with its namespace.
pub fn full(id: &str) -> String {
    match id.split_once(':') {
        Some(("", path)) => format!("minecraft:{path}"),
        Some(_) => id.to_owned(),
        None => format!("minecraft:{id}"),
    }
}

/// The tag of the biomes whose villagers wear the clothes of this type: `Lithostitched.vanillaToLithostitched`.
pub fn villager_tag(kind: &str) -> String {
    let kind = full(kind);
    let (space, path) = kind.split_once(':').unwrap_or_default();
    format!("{}:has_villager_type/{path}", if space == "minecraft" { "lithostitched" } else { space })
}

/// The other way around, from the file of such a tag: `lithostitched:worldgen/biome/has_villager_type/desert`.
pub fn villager_kind(file: &str) -> Option<String> {
    let (space, path) = file.split_once(":worldgen/biome/has_villager_type/")?;
    let space = if space == "lithostitched" { "minecraft" } else { space };
    let kind = format!("{space}:{path}");
    villager_tag(&kind).starts_with(file.split(':').next()?).then_some(kind)
}

/// The path of an id of ours, whatever it is written as: `lithostitched:add_features` gives `add_features`.
pub fn ours(id: &str) -> Option<&str> {
    id.strip_prefix("lithostitched:")
}

pub fn field<'a>(value: &'a Value, key: &str) -> Read<&'a Value> {
    value.get(key).ok_or_else(|| format!("No key {key}"))
}

pub fn text<'a>(value: &'a Value, key: &str) -> Read<&'a str> {
    field(value, key)?.as_str().ok_or_else(|| format!("{key}: not a string"))
}

pub fn id(value: &Value, key: &str) -> Read<String> {
    Ok(full(text(value, key)?))
}

pub fn array<'a>(value: &'a Value, key: &str) -> Read<&'a Vec<Value>> {
    field(value, key)?.as_array().ok_or_else(|| format!("{key}: not a list"))
}

pub fn float(value: &Value) -> Read<f64> {
    value.as_f64().ok_or_else(|| format!("Not a number: {value}"))
}

/// Java reads any number as a whole one by cutting off what is behind the point.
pub fn int(value: &Value) -> Read<i32> {
    match (value.as_i64(), value.as_f64()) {
        (Some(whole), _) => Ok(whole as i32),
        (None, Some(broken)) => Ok(broken as i32),
        _ => Err(format!("Not a number: {value}")),
    }
}

/// `optionalFieldOf(key, default)`: a wrong value is an error.
pub fn int_or(value: &Value, key: &str, default: i32) -> Read<i32> {
    value.get(key).map_or(Ok(default), int)
}

pub fn float_or(value: &Value, key: &str, default: f64) -> Read<f64> {
    value.get(key).map_or(Ok(default), float)
}

/// `fieldOf(key).orElse(default)`: a wrong value counts as the default.
pub fn bool_or_else(value: &Value, key: &str, default: bool) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// `compactListCodec`: one element, or a list of them.
pub fn one_or_more(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(list) => list.clone(),
        one => vec![one.clone()],
    }
}

/// A list of ids: one, or a list.
pub fn ids(value: &Value) -> Read<Vec<String>> {
    one_or_more(value)
        .iter()
        .map(|id| id.as_str().map(full).ok_or_else(|| format!("Not an id: {id}")))
        .collect()
}

/// A range: one number, `[from, to]`, or `{"min_inclusive": .., "max_inclusive": ..}` in which either side may be left out.
pub fn range(value: &Value) -> Read<(f64, f64)> {
    let (from, to) = match value {
        Value::Number(_) => (float(value)?, float(value)?),
        Value::Array(both) if both.len() == 2 => (float(&both[0])?, float(&both[1])?),
        Value::Object(sides) => {
            let side = |key: &str, none: f64| sides.get(key).and_then(Value::as_f64).unwrap_or(none);
            (side("min_inclusive", f64::MIN), side("max_inclusive", f64::MAX))
        }
        _ => return Err(format!("Not a range: {value}")),
    };
    if from > to {
        return Err("min_inclusive must be less than or equal to max_inclusive".into());
    }
    Ok((from, to))
}

/// Whether two pieces of JSON say the same, with ids read as the game reads them.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::String(a), Value::String(b)) => a == b || full(a) == full(b),
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

/// A list in which each entry has a weight; one without counts once.
pub fn weighted(value: &Value) -> Read<Vec<(Value, i32)>> {
    let list = value.as_array().ok_or_else(|| format!("Not a list: {value}"))?;
    list.iter()
        .map(|entry| match entry.get("data") {
            Some(data) => {
                let weight = int_or(entry, "weight", 1)?;
                if weight < 0 { Err(format!("Weight must not be negative: {weight}")) } else { Ok((data.clone(), weight)) }
            }
            None => Ok((entry.clone(), 1)),
        })
        .collect()
}

/// A range of whole numbers.
pub fn int_range(value: &Value) -> Read<(i32, i32)> {
    let (least, most) = range(value)?;
    // One that is too large becomes the largest there is.
    Ok((least as i32, most as i32))
}
