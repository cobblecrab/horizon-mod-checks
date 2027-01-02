//! Puts a world together from files: what the game prepared, then the mods' files, then those of the world's data packs.
use std::collections::BTreeMap;

use serde_json::Value;

use crate::world::{KINDS, World};

/// The kinds of tags the game prepares, and what it calls them. A file of a mod is in there already.
pub const TAGS: [(&str, &str); 5] = [
    ("block", "block_tags"),
    ("fluid", "fluid_tags"),
    ("worldgen/biome", "biome_tags"),
    ("worldgen/carver", "carver_tags"),
    ("worldgen/feature", "feature_tags"),
];

/// The game's preset lists of which biome belongs in which climate.
pub const PRESETS: &str = "presets";

/// The older names of folders, and today's.
const RENAMED: [(&str, &str); 2] =
    [("worldgen/configured_feature", "worldgen/feature"), ("worldgen/configured_carver", "worldgen/carver")];

/// What a file under `data/` is.
#[derive(Debug, PartialEq)]
pub enum File {
    /// An entry the game keeps, or one of this mod's: the kind and the id.
    Entry(String, String),
    /// The kind of thing the tag is about, and the tag's id.
    Tag(String, String),
}

/// What is at `path`, such as `data/a/lithostitched/region/b.json`. `None` for a file that says nothing about land.
pub fn file(path: &str) -> Option<File> {
    let (space, rest) = path.strip_prefix("data/")?.strip_suffix(".json")?.split_once('/')?;
    let id = |name: &str| format!("{space}:{name}");
    // `a/b/c/d` is `c/d` of the kind `a/b`.
    let deep = |rest: &str| {
        let (first, more) = rest.split_once('/')?;
        let (second, name) = more.split_once('/')?;
        let folder = format!("{first}/{second}");
        let folder = RENAMED.iter().find(|(old, _)| *old == folder).map_or(folder, |(_, new)| (*new).to_owned());
        Some((folder, id(name)))
    };
    if let Some(rest) = rest.strip_prefix("tags/") {
        let (kind, id) = match rest.split_once('/')? {
            ("worldgen" | "lithostitched", _) => deep(rest)?,
            (kind, name) => (kind.to_owned(), id(name)),
        };
        return Some(File::Tag(kind, id));
    }
    match rest.split_once('/')? {
        ("lithostitched", _) => deep(rest).map(|(kind, id)| File::Entry(kind, id)),
        ("worldgen", _) => {
            let (folder, id) = deep(rest)?;
            Some(File::Entry(KINDS.iter().find(|(name, _)| *name == folder)?.1.to_owned(), id))
        }
        (folder, name) => Some(File::Entry(KINDS.iter().find(|(kind, _)| *kind == folder)?.1.to_owned(), id(name))),
    }
}

impl World {
    /// What the game prepared, by the name of its collection: entries, or tags with everything the mods add.
    pub fn add_prepared(&mut self, name: &str, entries: BTreeMap<String, String>) {
        if let Some((kind, _)) = TAGS.iter().find(|(_, tags)| *tags == name) {
            for (id, text) in entries {
                self.add_tag_text(kind, &id, &text);
            }
            return;
        }
        for (id, text) in entries {
            self.registry(name).put_text(&id, text);
        }
    }

    /// One of the files of the game or of a mod, the lowest first. The game leaves out what it can't read itself, so
    /// that comes from here.
    pub fn add_mod_file(&mut self, path: &str, text: String) {
        match file(path) {
            Some(File::Entry(kind, id)) if kind.starts_with("lithostitched/") => self.registry(&kind).put_text(&id, text),
            // A file with this key adds to others and is no entry itself.
            Some(File::Entry(kind, id)) if !self.registry(&kind).has(&id) && !text.contains("\"horizon:add_to\"") => {
                self.registry(&kind).put_text(&id, text);
            }
            Some(File::Tag(kind, id)) if TAGS.iter().all(|(known, _)| *known != kind) => {
                self.add_tag_text(&kind, &id, &text);
            }
            _ => {}
        }
    }

    /// One of a data pack's files, the lowest pack first.
    pub fn add_pack_file(&mut self, path: &str, text: String) {
        match file(path) {
            Some(File::Entry(kind, id)) => self.registry(&kind).put_text(&id, text),
            Some(File::Tag(kind, id)) => self.add_tag_text(&kind, &id, &text),
            None => {}
        }
    }

    fn add_tag_text(&mut self, kind: &str, id: &str, text: &str) {
        match serde_json::from_str::<Value>(text) {
            Ok(file) => self.add_tag(kind, id, file),
            Err(error) => self.note(format!("Couldn't read tag {id} of '{kind}': {error}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_files_belong() {
        let entry = |kind: &str, id: &str| Some(File::Entry(kind.into(), id.into()));
        let tag = |kind: &str, id: &str| Some(File::Tag(kind.into(), id.into()));
        assert_eq!(file("data/a/lithostitched/region/b/c.json"), entry("lithostitched/region", "a:b/c"));
        assert_eq!(file("data/a/worldgen/configured_feature/b.json"), entry("features", "a:b"));
        assert_eq!(file("data/a/dimension/b/c.json"), entry("dimensions", "a:b/c"));
        assert_eq!(file("data/a/tags/worldgen/biome/b/c.json"), tag("worldgen/biome", "a:b/c"));
        assert_eq!(file("data/a/tags/lithostitched/region/b.json"), tag("lithostitched/region", "a:b"));
        assert_eq!(file("data/a/tags/block/mineable/axe.json"), tag("block", "a:mineable/axe"));
        assert_eq!(file("data/a/recipe/b.json"), None);
        assert_eq!(file("data/a/structure/b.nbt"), None);
        assert_eq!(file("assets/a/lithostitched/region/b.json"), None);
    }

    #[test]
    fn what_wins() {
        let mut world = World::default();
        let one = |id: &str, text: &str| BTreeMap::from([(id.to_owned(), text.to_owned())]);
        world.add_prepared("biomes", one("a:b", "1"));
        world.add_prepared("block_tags", one("a:t", r#"{"values":["a:x"]}"#));
        world.add_mod_file("data/a/worldgen/biome/b.json", "2".into());
        world.add_mod_file("data/a/worldgen/biome/c.json", "3".into());
        world.add_mod_file("data/a/tags/block/t.json", r#"{"values":["a:y"]}"#.into());
        world.add_mod_file("data/a/tags/worldgen/structure/t.json", r#"{"values":["a:y"]}"#.into());
        world.add_pack_file("data/a/tags/block/t.json", r#"{"values":["a:z"]}"#.into());
        assert_eq!(world.get("biomes", "a:b"), Some(&Value::from(1)));
        assert_eq!(world.get("biomes", "a:c"), Some(&Value::from(3)));
        world.add_pack_file("data/a/worldgen/biome/b.json", "4".into());
        assert_eq!(world.get("biomes", "a:b"), Some(&Value::from(4)));
        assert_eq!(world.tag("block", "a:t"), ["a:x", "a:z"]);
        assert_eq!(world.tag("worldgen/structure", "a:t"), ["a:y"]);
        // Nothing here counts as changed by this mod.
        assert!(world.changes().is_empty());
    }
}
