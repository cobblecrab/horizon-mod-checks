//! Which biomes there are and what the list tells about them (`BiomeUtils`, `SyncPacket`).
use crate::java;
use mod_api::PayloadCodec;
use regex_lite::Regex;
use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

/// What the server tells a player who opens the list (`SyncPacket`), with each biome's tags: a player's own game can't
/// list those here.
#[derive(PayloadCodec, Clone, Debug, Default, PartialEq)]
pub struct News {
    pub can_teleport: bool,
    pub max_next_searches: i32,
    pub infinite_xp: bool,
    pub biomes: Vec<Biome>,
}

#[derive(PayloadCodec, Clone, Debug, Default, PartialEq)]
pub struct Biome {
    pub id: String,
    /// Where it can be.
    pub dimensions: Vec<String>,
    /// The levels a search for it costs.
    pub levels: i32,
    /// Its tags that begin with `is_`.
    pub tags: Vec<String>,
}

/// `convertToRegex`. Only `*`, `?` and `.` are special to the original, the rest goes to Java's own patterns as it is.
/// None for something that is no pattern: Java then drops what it was doing and says so in the log.
fn pattern(glob: &str) -> Option<Regex> {
    let mut regex = String::from(r"\A(?:^");
    for c in glob.chars() {
        match c {
            '*' => regex.push_str(".*"),
            '?' => regex.push('.'),
            '.' => regex.push_str(r"\."),
            c => regex.push(c),
        }
    }
    regex.push_str(r"$)\z");
    Regex::new(&regex).map_err(|error| say!("[naturescompass] {glob:?} in naturescompass-common.toml: {error}")).ok()
}

/// `biomeIsBlacklisted` for many biomes.
pub struct Blacklist(Vec<Regex>);

impl Blacklist {
    pub fn new(globs: &[String]) -> Option<Self> {
        globs.iter().map(|glob| pattern(glob)).collect::<Option<_>>().map(Self)
    }

    pub fn holds(&self, biome: &str) -> bool {
        self.0.iter().any(|glob| glob.is_match(biome))
    }
}

/// `getXpLevelsForBiome` for many biomes: the first of the settings that fits counts, in the order Java's map has them.
pub struct Levels {
    default: i32,
    own: Vec<(Regex, i32)>,
}

impl Levels {
    pub fn new(default: i32, overrides: &[String]) -> Option<Self> {
        let mut own: Vec<(String, i32)> = Vec::new();
        for line in overrides {
            let mut parts: Vec<&str> = line.split(',').collect();
            while parts.len() > 1 && parts.last() == Some(&"") {
                parts.pop();
            }
            let [glob, levels] = parts[..] else { continue };
            let Ok(levels) = levels.parse::<i32>() else { continue };
            match own.iter_mut().find(|(known, _)| known == glob) {
                Some(known) => known.1 = levels,
                None => own.push((glob.to_owned(), levels)),
            }
        }
        let order = java::hash_order(own.iter().map(|(glob, _)| glob.clone()));
        let own = order.into_iter().map(|glob| {
            let levels = own.iter().find(|(known, _)| *known == glob).map_or(0, |known| known.1);
            pattern(&glob).map(|glob| (glob, levels.min(3)))
        });
        Some(Self { default, own: own.collect::<Option<_>>()? })
    }

    pub fn of(&self, biome: &str) -> i32 {
        self.own.iter().find(|(glob, _)| glob.is_match(biome)).map_or(self.default, |own| own.1)
    }
}

/// What the player's own game knows.
pub trait Known {
    /// The text for a key in the player's language.
    fn text(&self, key: &str) -> Option<String>;
    /// The name of a mod.
    fn mod_name(&self, id: &str) -> Option<String>;
    /// Temperature and rainfall.
    fn climate(&self, biome: &str) -> Option<[f32; 2]>;
}

/// `I18n.get`.
pub fn say(known: &dyn Known, key: &str) -> String {
    known.text(key).unwrap_or_else(|| key.to_owned())
}

/// `Util.makeDescriptionId`.
fn key(kind: &str, id: &str) -> String {
    let (space, path) = id.split_once(':').unwrap_or(("minecraft", id));
    format!("{kind}.{space}.{}", path.replace('/', "."))
}

/// `getBiomeName`.
pub fn name(known: &dyn Known, biome: &str) -> String {
    say(known, &key("biome", biome))
}

/// `getBiomeNameForDisplay`: ForestHills becomes Forest Hills.
fn spaced(name: &str) -> String {
    let mut fixed = String::new();
    let mut before = ' ';
    for c in name.chars() {
        if c.is_uppercase() && before.is_lowercase() {
            fixed.push(' ');
        }
        fixed.push(c);
        before = c;
    }
    fixed
}

/// `getBiomeSource`.
fn source(known: &dyn Known, biome: &str) -> String {
    match biome.split(':').next() {
        Some("minecraft") => "Minecraft".into(),
        Some(id) => known.mod_name(id).unwrap_or_else(|| id.into()),
        None => String::new(),
    }
}

/// `getBiomeTags`: the first tag with a name of its own is the whole answer, else all of them. In Java the order of a
/// biome's tags is another one each time the game starts, so a deep ocean's line says Ocean one day and Deep Ocean the next.
fn tags(known: &dyn Known, tags: &[String]) -> String {
    static ORDER: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    let mut tags: Vec<&String> = tags.iter().collect();
    tags.sort_by_cached_key(|tag| ORDER.hash_one(tag));
    let mut words: Vec<String> = Vec::new();
    for tag in tags {
        let (space, path) = tag.split_once(':').unwrap_or(("minecraft", tag));
        if !path.starts_with("is_") || path == "is_overworld" {
            continue;
        }
        let path = path[3..].split('/').next().unwrap_or_default();
        for kind in ["biome", "category"] {
            if let Some(text) = known.text(&format!("{kind}.{space}.{path}")) {
                return text;
            }
        }
        let word = java::capitalize(&path.replace('_', " "));
        if !words.contains(&word) {
            words.push(word);
        }
    }
    if words.is_empty() {
        words.push(say(known, "string.naturescompass.none"));
    }
    words.sort_by(|a, b| java::compare(a, b));
    words.join(", ")
}

/// `dimensionIdsToString`.
fn dimensions(known: &dyn Known, ids: &[String]) -> String {
    let name = |id: &String| {
        known.text(&key("dimension", id)).unwrap_or_else(|| {
            let path = id.split_once(':').map_or(id.as_str(), |id| id.1);
            java::capitalize(&path.replace('_', " "))
        })
    };
    java::hash_order(ids.iter().map(name)).join(", ")
}

/// One biome as the list shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    /// The name with the spaces it may lack.
    pub title: String,
    pub source: String,
    pub tags: String,
    pub dimensions: String,
    pub levels: i32,
    pub rainfall: f32,
    pub temperature: f32,
}

impl Row {
    pub fn new(known: &dyn Known, biome: &Biome, fix_names: bool) -> Self {
        let name = name(known, &biome.id);
        let climate = known.climate(&biome.id);
        let [temperature, rainfall] = climate.unwrap_or_default();
        Self {
            title: if fix_names { spaced(&name) } else { name.clone() },
            name,
            source: source(known, &biome.id),
            tags: tags(known, if climate.is_some() { &biome.tags } else { &[] }),
            dimensions: dimensions(known, &biome.dimensions),
            levels: biome.levels,
            rainfall,
            temperature,
            id: biome.id.clone(),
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
                "biome.minecraft.forest" => "Forest",
                "biome.minecraft.plains" => "Plains",
                "biome.minecraft.desert" => "Desert",
                "biome.minecraft.birch_forest" => "Birch Forest",
                "biome.hills.foresthills" => "ForestHills",
                "dimension.minecraft.overworld" => "Overworld",
                "string.naturescompass.none" => "None",
                _ => return None,
            };
            Some(text.into())
        }
        fn mod_name(&self, id: &str) -> Option<String> {
            (id == "hills").then(|| "More Hills".into())
        }
        fn climate(&self, biome: &str) -> Option<[f32; 2]> {
            Some(if biome == "minecraft:desert" { [2.0, 0.0] } else { [0.8, 0.4] })
        }
    }

    fn texts(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    #[test]
    fn stars_and_question_marks_in_the_settings() {
        let list = Blacklist::new(&texts(&["minecraft:savanna", "minecraft:*ocean*", "a:b?d", "x:a.b"])).unwrap();
        for biome in ["minecraft:savanna", "minecraft:deep_ocean", "minecraft:ocean", "a:bcd", "x:a.b"] {
            assert!(list.holds(biome), "{biome}");
        }
        for biome in ["minecraft:savanna_plateau", "minecraft:river", "a:bd", "x:a_b"] {
            assert!(!list.holds(biome), "{biome}");
        }
        assert!(Blacklist::new(&texts(&["minecraft:("])).is_none());
    }

    #[test]
    fn levels_per_biome() {
        let lines = ["minecraft:deep_dark,3", "minecraft:end*,2", "minecraft:*caves,9", "broken", "a,b", "c,1,2", "minecraft:plains, 1", "d:e,2,"];
        let levels = Levels::new(1, &texts(&lines)).unwrap();
        for (biome, cost) in [("minecraft:deep_dark", 3), ("minecraft:end_highlands", 2), ("minecraft:lush_caves", 3), ("minecraft:plains", 1), ("d:e", 2)] {
            assert_eq!(levels.of(biome), cost, "{biome}");
        }
        // Two that fit: which one counts is up to Java's map, and that changes with how many there are. Java 21 said this.
        let mut lines = texts(&["minecraft:*caves,1", "minecraft:end*,2"]);
        assert_eq!(Levels::new(0, &lines).unwrap().of("minecraft:end_caves"), 1);
        lines.extend("abcdefghijk".chars().map(|c| format!("{c},3")));
        assert_eq!(Levels::new(0, &lines).unwrap().of("minecraft:end_caves"), 2);
    }

    #[test]
    fn a_row_tells_what_the_original_tells() {
        let biome = Biome {
            id: "hills:foresthills".into(),
            dimensions: texts(&["minecraft:overworld", "other:deep_place"]),
            levels: 2,
            tags: texts(&["c:is_wet/overworld", "c:is_dense_vegetation", "c:is_overworld", "c:is_wet", "minecraft:has_structure/mineshaft"]),
        };
        let row = Row::new(&English, &biome, true);
        assert_eq!((row.name.as_str(), row.title.as_str()), ("ForestHills", "Forest Hills"));
        assert_eq!((row.source.as_str(), row.tags.as_str()), ("More Hills", "Dense Vegetation, Wet"));
        assert_eq!(row.dimensions, java::hash_order(texts(&["Overworld", "Deep Place"])).join(", "));
        assert_eq!(Row::new(&English, &biome, false).title, "ForestHills");
        // `minecraft:is_forest` has a name of its own, that of the biome.
        let forest = Biome { id: "minecraft:forest".into(), tags: texts(&["c:is_cold", "minecraft:is_forest"]), ..Biome::default() };
        let row = Row::new(&English, &forest, true);
        assert_eq!((row.source.as_str(), row.tags.as_str()), ("Minecraft", "Forest"));
        let nothing = Biome { id: "a:b".into(), ..Biome::default() };
        let row = Row::new(&English, &nothing, true);
        assert_eq!((row.name.as_str(), row.source.as_str(), row.tags.as_str()), ("biome.a.b", "a", "None"));
    }
}
