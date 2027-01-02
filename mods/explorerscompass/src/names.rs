//! What the list and the lines on the screen call things (`StructureUtils`).
use std::sync::Arc;

use crate::java;
use crate::server::Structure;
use crate::settings::Client;
use crate::settings;

/// What the player's own game knows.
pub trait Known {
    /// The text for a key in the player's language.
    fn text(&self, key: &str) -> Option<String>;
    /// The name of a mod.
    fn mod_name(&self, id: &str) -> Option<String>;
}

/// `I18n.get`.
pub fn say(known: &dyn Known, key: &str) -> String {
    known.text(key).unwrap_or_else(|| key.to_owned())
}

/// The text for an identifier, or else what comes after its colon, with capitals.
fn translated(known: &dyn Known, kind: &str, id: &str) -> String {
    let (space, path) = id.split_once(':').unwrap_or(("minecraft", id));
    // `Util.makeDescriptionId`
    let key = format!("{kind}.{space}.{}", path.replace('/', "."));
    known.text(&key).filter(|text| *text != key).unwrap_or_else(|| plain(path))
}

fn plain(path: &str) -> String {
    java::capitalize(&path.replace('_', " "))
}

/// `getStructureName`. Its groups are named with it too.
pub fn structure(known: &dyn Known, settings: &Arc<Client>, id: &str) -> String {
    if settings.translate_structure_names {
        translated(known, "structure", id)
    } else {
        plain(id.split_once(':').map_or(id, |id| id.1))
    }
}

/// `getStructureSource`.
fn source(known: &dyn Known, id: &str) -> String {
    match id.split_once(':').map_or("minecraft", |id| id.0) {
        "minecraft" => "Minecraft".into(),
        id => known.mod_name(id).unwrap_or_else(|| id.into()),
    }
}

/// `dimensionIdsToString`: each name once, in the order Java's `HashSet` has them.
fn dimensions(known: &dyn Known, ids: &[String]) -> String {
    let mut names: Vec<String> = Vec::new();
    for id in ids {
        let name = translated(known, "dimension", id);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    java::hash_order(names, |name| name).join(", ")
}

/// One structure as the list shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub source: String,
    /// The group's identifier, and what it is called.
    pub group: String,
    pub group_name: String,
    pub dimensions: String,
    pub levels: i32,
}

impl Row {
    pub fn new(known: &dyn Known, of: &Structure) -> Self {
        let settings = settings::client();
        Self {
            name: structure(known, &settings, &of.id),
            source: source(known, &of.id),
            // The original looks the group's name up as if that were a key again.
            group_name: say(known, &structure(known, &settings, &of.group)),
            dimensions: dimensions(known, &of.dimensions),
            levels: of.levels,
            id: of.id.clone(),
            group: of.group.clone(),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A game in English with one other mod.
    pub struct English;

    impl Known for English {
        fn text(&self, key: &str) -> Option<String> {
            let text = match key {
                "structure.minecraft.village_plains" => "Village Plains!",
                "structure.other.a.b" => "Slashed",
                "dimension.minecraft.overworld" => "The Overworld",
                "string.explorerscompass.status" => "Status",
                "string.explorerscompass.found" => "Found",
                _ => return None,
            };
            Some(text.into())
        }
        fn mod_name(&self, id: &str) -> Option<String> {
            (id == "other").then(|| "Other Mod".into())
        }
    }

    #[test]
    fn a_row_tells_what_the_original_tells() {
        let _alone = settings::tests::alone();
        settings::load(mod_api::ConfigKind::Client, settings::CLIENT_TEXT);
        let texts = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect::<Vec<_>>();
        let dimensions = texts(&["minecraft:overworld", "x:deep_place", "y:deep_place"]);
        let village = Structure { id: "minecraft:village_plains".into(), dimensions, group: "minecraft:villages".into(), levels: 2 };
        let row = Row::new(&English, &village);
        assert_eq!([&row.name, &row.source, &row.group_name], ["Village Plains!", "Minecraft", "Villages"]);
        assert_eq!(row.dimensions, java::hash_order(texts(&["The Overworld", "Deep Place"]), |name| name).join(", "));
        let other = Structure { id: "other:a/b".into(), group: "explorerscompass:none".into(), ..Structure::default() };
        let row = Row::new(&English, &other);
        assert_eq!([&row.name, &row.source, &row.group_name, &row.dimensions], ["Slashed", "Other Mod", "None", ""]);
        settings::load(mod_api::ConfigKind::Client, &settings::CLIENT_TEXT.replace("translateStructureNames = true", "translateStructureNames = false"));
        let [village, other] = [village, other].map(|of| Row::new(&English, &of).name);
        settings::load(mod_api::ConfigKind::Client, settings::CLIENT_TEXT);
        assert_eq!([village, other], ["Village Plains", "A/b"]);
        assert_eq!(source(&English, "nowhere:a"), "nowhere");
    }
}
