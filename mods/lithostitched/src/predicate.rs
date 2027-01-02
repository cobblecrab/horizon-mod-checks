//! Load predicates: whether a file counts in this game at all.
use serde_json::Value;

use crate::json::{Read, array, field, ours, range, text};
use crate::world::World;

/// What the predicate says. An error when it can't be read.
pub fn test(world: &World, predicate: &Value) -> Read<bool> {
    let kind = text(predicate, "type")?;
    Ok(match ours(kind) {
        Some("true") => true,
        Some("not") => !test(world, field(predicate, "predicate")?)?,
        // Every one has to be readable, also behind the one that decides.
        Some("all_of") => each(world, predicate)?.iter().all(|yes| *yes),
        Some("any_of") => each(world, predicate)?.iter().any(|yes| *yes),
        // This stands in for the NeoForge version, which is the one in the pack.
        Some("loader") => text(predicate, "loader")? == "neoforge",
        Some("mod_loaded") => world.mods.contains(text(predicate, "mod_id")?),
        Some("pack_format") => {
            let (from, to) = range(field(predicate, "supported_formats")?)?;
            (from..=to).contains(&f64::from(world.format))
        }
        _ => match crate::api::predicate(kind) {
            Some(theirs) => theirs(world, predicate)?,
            None => return Err(format!("Unknown load predicate {kind}")),
        },
    })
}

fn each(world: &World, predicate: &Value) -> Read<Vec<bool>> {
    array(predicate, "predicates")?.iter().map(|one| test(world, one)).collect()
}

/// Whether a file with this content counts. A `predicate` that can't be read counts as none.
pub fn counts(world: &World, file: &Value) -> bool {
    file.get("predicate")
        .is_none_or(|predicate| test(world, predicate).unwrap_or(true))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn predicates() {
        let mut world = World { format: 129, ..World::default() };
        world.mods.insert("tectonic".into());
        let yes = |predicate: Value| test(&world, &predicate).unwrap();
        let there = json!({"type": "lithostitched:mod_loaded", "mod_id": "tectonic"});
        let gone = json!({"type": "lithostitched:mod_loaded", "mod_id": "terralith"});
        assert!(yes(there.clone()));
        assert!(!yes(gone.clone()));
        assert!(yes(json!({"type": "lithostitched:not", "predicate": gone})));
        assert!(!yes(json!({"type": "lithostitched:all_of", "predicates": [there, gone]})));
        assert!(yes(json!({"type": "lithostitched:any_of", "predicates": [there, gone]})));
        assert!(yes(json!({"type": "lithostitched:loader", "loader": "neoforge"})));
        assert!(!yes(json!({"type": "lithostitched:loader", "loader": "fabric"})));
        assert!(yes(json!({"type": "lithostitched:pack_format", "supported_formats": {"min_inclusive": 100}})));
        assert!(!yes(json!({"type": "lithostitched:pack_format", "supported_formats": [1, 100]})));
    }

    #[test]
    fn one_that_cannot_be_read_counts_as_none() {
        let world = World::default();
        assert!(counts(&world, &json!({"predicate": {"type": "other:thing"}})));
        assert!(counts(&world, &json!({})));
        assert!(!counts(&world, &json!({"predicate": {"type": "lithostitched:loader", "loader": "fabric"}})));
    }
}
