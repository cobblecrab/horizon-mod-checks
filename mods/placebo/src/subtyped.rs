//! `SubtypedSerializer` and `CodecMap`: files that say with `type` what they are, for a registry with things of several kinds.
use mod_api::serde_json::Value;

use crate::registry::Facts;

pub type ReadOne<T> = fn(&Value, &dyn Facts) -> Result<T, String>;

pub struct Kinds<T: 'static> {
    /// What it's called when something is wrong.
    pub name: &'static str,
    pub kinds: &'static [(&'static str, ReadOne<T>)],
    /// For a file without a type, or with one nobody knows.
    pub usual: Option<ReadOne<T>>,
}

impl<T> Kinds<T> {
    pub fn read(&self, value: &Value, facts: &dyn Facts) -> Result<T, String> {
        let kind = value.get("type").and_then(Value::as_str);
        let known = kind.and_then(|kind| {
            let kind = if kind.contains(':') { kind.to_owned() } else { format!("minecraft:{kind}") };
            self.kinds.iter().find(|(name, _)| *name == kind)
        });
        match known.map(|(_, read)| *read).or(self.usual) {
            Some(read) => read(value, facts),
            None => Err(format!("Failure when parsing a {}. Unrecognized type: {}", self.name, kind.unwrap_or("null"))),
        }
    }
}
