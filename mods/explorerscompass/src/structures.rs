//! Which structures there are, in which group and dimension, what a search costs, and how each is placed.
//!
//! Read from the world's data packs, in the order in which the game has them.
use std::collections::{BTreeMap, BTreeSet, HashSet};

use regex_lite::Regex;
use serde_json::Value;

use crate::java;
use crate::settings::Common;

/// What `StructureUtils.getGroupForStructure` says of a structure without a set.
pub const NO_GROUP: &str = "explorerscompass:none";

/// How a structure set spreads its structures.
#[derive(Clone, Debug, PartialEq)]
pub enum Spread {
    /// One place in every square of `spacing` chunks.
    Random { spacing: i32, separation: i32, triangular: bool, salt: i32 },
    /// Rings around the middle of the world.
    Rings,
    /// Anything else, such as a mod's own.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub id: String,
    pub structures: Vec<String>,
    pub spread: Spread,
    /// Where in its chunk a structure is said to be.
    pub offset: [i32; 3],
}

impl Set {
    fn read(id: &str, json: &[u8]) -> Option<Self> {
        let json: Value = serde_json::from_slice(json).ok()?;
        let structures = json["structures"].as_array()?.iter();
        let structures = structures.filter_map(|entry| entry["structure"].as_str().map(full)).collect();
        let placement = &json["placement"];
        let whole = |name: &str| placement[name].as_i64().map(|number| number as i32);
        let spread = match full(placement["type"].as_str()?).as_str() {
            "minecraft:random_spread" => Spread::Random {
                spacing: whole("spacing")?,
                separation: whole("separation")?,
                triangular: placement["spread_type"].as_str() == Some("triangular"),
                salt: whole("salt")?,
            },
            "minecraft:concentric_rings" => Spread::Rings,
            _ => Spread::Other,
        };
        let offset = &placement["locate_offset"];
        let offset = [0, 1, 2].map(|i| offset[i].as_i64().unwrap_or(0) as i32);
        Some(Self { id: id.to_owned(), structures, spread, offset })
    }

    /// `StructurePlacement.getLocatePos`.
    pub fn place(&self, chunk: [i32; 2]) -> [i32; 3] {
        let [x, y, z] = self.offset;
        [chunk[0].wrapping_mul(16).wrapping_add(x), y, chunk[1].wrapping_mul(16).wrapping_add(z)]
    }
}

/// A dimension and every biome that can be in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Dimension {
    pub id: String,
    pub biomes: BTreeSet<String>,
}

/// Every structure and set of a world. It never changes while the world is open.
#[derive(Debug, Default)]
pub struct Catalogue {
    /// Each structure in the game's order, with the biomes it can be in.
    structures: Vec<(String, BTreeSet<String>)>,
    sets: Vec<Set>,
    dimensions: Vec<Dimension>,
}

/// An id with its namespace.
fn full(id: &str) -> String {
    if id.contains(':') { id.to_owned() } else { format!("minecraft:{id}") }
}

impl Catalogue {
    /// The biome tags that the files of the structures name.
    pub fn tags(structures: &[(String, Vec<u8>)]) -> Vec<String> {
        let mut tags = BTreeSet::new();
        for (_, json) in structures {
            let Ok(json) = serde_json::from_slice::<Value>(json) else { continue };
            let biomes = &json["biomes"];
            let entries = biomes.as_array().map_or(std::slice::from_ref(biomes), Vec::as_slice);
            tags.extend(entries.iter().filter_map(|entry| entry.as_str()?.strip_prefix('#')).map(full));
        }
        tags.into_iter().collect()
    }

    /// From the files of the structures and of the sets, each in the game's order. `tag` answers with a biome tag's biomes.
    pub fn read(
        structures: &[(String, Vec<u8>)],
        sets: &[(String, Vec<u8>)],
        dimensions: Vec<Dimension>,
        tag: impl Fn(&str) -> Vec<String>,
    ) -> Self {
        let mut tags: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut biomes_of = |entry: &Value| -> Vec<String> {
            let mut biomes = Vec::new();
            let entries = entry.as_array().map_or(std::slice::from_ref(entry), Vec::as_slice);
            for name in entries.iter().filter_map(Value::as_str) {
                match name.strip_prefix('#') {
                    Some(name) => biomes.extend(tags.entry(full(name)).or_insert_with(|| tag(&full(name))).iter().cloned()),
                    None => biomes.push(full(name)),
                }
            }
            biomes
        };
        let structures = structures.iter().filter_map(|(id, json)| {
            let json: Value = serde_json::from_slice(json).ok()?;
            Some((id.clone(), biomes_of(&json["biomes"]).into_iter().collect()))
        });
        Self {
            structures: structures.collect(),
            sets: sets.iter().filter_map(|(id, json)| Set::read(id, json)).collect(),
            dimensions,
        }
    }

    fn biomes(&self, structure: &str) -> Option<&BTreeSet<String>> {
        self.structures.iter().find(|(id, _)| id == structure).map(|(_, biomes)| biomes)
    }

    /// The structures of a group.
    pub fn group(&self, group: &str) -> Vec<String> {
        self.sets.iter().find(|set| set.id == group).map(|set| set.structures.clone()).unwrap_or_default()
    }

    /// The group of a structure. None for one that doesn't exist.
    pub fn group_of(&self, structure: &str) -> Option<&str> {
        self.biomes(structure)?;
        let set = self.sets.iter().find(|set| set.structures.iter().any(|id| id == structure));
        Some(set.map_or(NO_GROUP, |set| &set.id))
    }

    /// The dimensions a structure can be in.
    pub fn dimensions(&self, structure: &str) -> Vec<String> {
        let Some(biomes) = self.biomes(structure) else {
            return Vec::new();
        };
        let dimensions = self.dimensions.iter().filter(|dimension| !dimension.biomes.is_disjoint(biomes));
        dimensions.map(|dimension| dimension.id.clone()).collect()
    }

    /// The structures that can be chosen, in the game's order.
    pub fn allowed(&self, blacklist: &[String], hidden: &HashSet<String>) -> Result<Vec<String>, regex_lite::Error> {
        let blacklist = blacklist.iter().map(|glob| pattern(glob)).collect::<Result<Vec<_>, _>>()?;
        let ids = self.structures.iter().map(|(id, _)| id);
        Ok(ids.filter(|id| !blacklist.iter().any(|glob| glob.is_match(id)) && !hidden.contains(*id)).cloned().collect())
    }

    /// The ways `structures` are placed in `dimension`, each with those of them it places
    /// (`SearchWorkerManager.createWorkers`, `ChunkGeneratorStructureState.getPlacementsForStructure`). `only` are the
    /// sets a superflat world is limited to.
    pub fn placements(&self, structures: &[String], dimension: &str, only: Option<&HashSet<String>>) -> Vec<(Set, Vec<String>)> {
        let Some(dimension) = self.dimensions.iter().find(|other| other.id == dimension) else {
            return Vec::new();
        };
        let mut placements: Vec<(Set, Vec<String>)> = Vec::new();
        for structure in structures {
            if !self.biomes(structure).is_some_and(|biomes| !biomes.is_disjoint(&dimension.biomes)) {
                continue;
            }
            for set in self.sets.iter().filter(|set| only.is_none_or(|only| only.contains(&set.id))) {
                if !set.structures.contains(structure) {
                    continue;
                }
                match placements.iter_mut().find(|(other, _)| other.id == set.id) {
                    Some((_, placed)) => placed.push(structure.clone()),
                    None => placements.push((set.clone(), vec![structure.clone()])),
                }
            }
        }
        placements
    }
}

/// A name with both its halves, as Java's `Identifier` reads one. None for a text that can't be one.
pub fn whole_id(text: &str) -> Option<String> {
    let (space, path) = text.split_once(':').unwrap_or(("", text));
    let space = if space.is_empty() { "minecraft" } else { space };
    let right = |part: &str, slash: bool| part.bytes().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.') || slash && c == b'/');
    (right(space, false) && right(path, true)).then(|| format!("{space}:{path}"))
}

/// `StructureUtils.convertToRegex`. What isn't `*`, `?` or a point keeps the meaning it has in a pattern of Java's.
fn pattern(glob: &str) -> Result<Regex, regex_lite::Error> {
    let mut pattern = String::from("^(?:^");
    for letter in glob.chars() {
        match letter {
            '*' => pattern.push_str(".*"),
            '?' => pattern.push('.'),
            '.' => pattern.push_str("\\."),
            letter => pattern.push(letter),
        }
    }
    Regex::new(&(pattern + "$)$"))
}

/// What a search costs each structure or group, in levels.
pub struct Costs {
    default: i32,
    /// In the order in which the original tries them, which is that of Java's `HashMap`.
    own: Vec<(String, i32)>,
}

impl Costs {
    pub fn new(default: i32, settings: &[String]) -> Self {
        let mut own: Vec<(String, i32)> = Vec::new();
        for setting in settings {
            let [glob, levels] = java::split_commas(setting)[..] else {
                continue;
            };
            let Ok(levels) = levels.parse() else {
                continue;
            };
            match own.iter_mut().find(|(other, _)| other == glob) {
                Some((_, before)) => *before = levels,
                None => own.push((glob.to_owned(), levels)),
            }
        }
        Self { default, own: java::hash_order(own, |(glob, _)| glob) }
    }

    pub fn of(&self, structure: &str) -> Result<i32, regex_lite::Error> {
        for (glob, levels) in &self.own {
            if pattern(glob)?.is_match(structure) {
                return Ok((*levels).min(3));
            }
        }
        Ok(self.default)
    }
}

impl TryFrom<&Common> for Costs {
    type Error = String;
    fn try_from(common: &Common) -> Result<Self, String> {
        let own = common.per_structure_xp_levels.as_ref().map_err(|error| error.told())?;
        Ok(Self::new(common.default_xp_levels, own))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn files(files: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
        files.iter().map(|(id, json)| ((*id).to_owned(), json.as_bytes().to_vec())).collect()
    }
    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    pub fn world() -> Catalogue {
        let structures = files(&[
            ("minecraft:fortress", r##"{"type":"minecraft:fortress","biomes":"#minecraft:is_nether"}"##),
            ("minecraft:igloo", r#"{"type":"minecraft:igloo","biomes":["snowy_plains"]}"#),
            ("a:lonely", r#"{"type":"minecraft:igloo","biomes":"minecraft:plains"}"#),
            ("minecraft:village_plains", r#"{"type":"minecraft:jigsaw","biomes":["minecraft:plains"]}"#),
            ("minecraft:village_snowy", r#"{"type":"minecraft:jigsaw","biomes":["minecraft:snowy_plains"]}"#),
        ]);
        let sets = files(&[
            (
                "a:more_villages",
                r#"{"structures":[{"structure":"minecraft:village_plains","weight":1}],
                "placement":{"type":"concentric_rings","locate_offset":[9,0,9]}}"#,
            ),
            (
                "minecraft:nether",
                r#"{"structures":[{"structure":"minecraft:fortress","weight":2}],"placement":
                {"type":"minecraft:random_spread","spacing":27,"separation":4,"salt":30084232}}"#,
            ),
            (
                "minecraft:villages",
                r#"{"structures":[{"structure":"village_plains","weight":1},{"structure":"minecraft:village_snowy",
                "weight":1}],"placement":{"type":"minecraft:random_spread","spacing":34,"separation":8,"salt":10387312,
                "spread_type":"triangular"}}"#,
            ),
        ]);
        let dimension = |id: &str, biomes: &[&str]| Dimension {
            id: id.to_owned(),
            biomes: biomes.iter().map(|biome| (*biome).to_owned()).collect(),
        };
        let dimensions = vec![
            dimension("minecraft:overworld", &["minecraft:plains", "minecraft:snowy_plains"]),
            dimension("minecraft:the_nether", &["minecraft:nether_wastes"]),
            dimension("a:snow", &["minecraft:snowy_plains"]),
        ];
        Catalogue::read(&structures, &sets, dimensions, |tag| match tag {
            "minecraft:is_nether" => names(&["minecraft:nether_wastes"]),
            _ => vec![],
        })
    }

    #[test]
    fn a_name_gets_both_its_halves() {
        for (text, whole) in [("near", "minecraft:near"), (":near", "minecraft:near"), ("a:b/c.d-e_1", "a:b/c.d-e_1"), ("a:", "a:"), ("", "minecraft:")] {
            assert_eq!(whole_id(text).as_deref(), Some(whole));
        }
        for text in ["Near", "a:b:c", "a/b:c", "a b", "é"] {
            assert_eq!(whole_id(text), None, "{text}");
        }
    }

    #[test]
    fn a_group_is_the_first_set_that_has_the_structure() {
        let world = world();
        assert_eq!(world.group_of("minecraft:village_plains"), Some("a:more_villages"));
        assert_eq!(world.group_of("minecraft:village_snowy"), Some("minecraft:villages"));
        assert_eq!(world.group_of("a:lonely"), Some(NO_GROUP));
        assert_eq!(world.group_of("a:nothing"), None);
        assert_eq!(world.group("minecraft:villages"), ["minecraft:village_plains", "minecraft:village_snowy"]);
        assert!(world.group("a:nothing").is_empty());
    }

    #[test]
    fn a_structure_is_in_every_dimension_with_one_of_its_biomes() {
        let world = world();
        assert_eq!(world.dimensions("minecraft:village_snowy"), ["minecraft:overworld", "a:snow"]);
        assert_eq!(world.dimensions("minecraft:fortress"), ["minecraft:the_nether"]);
    }

    #[test]
    fn the_blacklist_and_the_hidden_ones_are_left_out() {
        let world = world();
        let allowed = |blacklist: &[&str], hidden: &[&str]| {
            world.allowed(&names(blacklist), &hidden.iter().map(|id| (*id).to_owned()).collect()).unwrap()
        };
        let all = ["minecraft:fortress", "minecraft:igloo", "a:lonely", "minecraft:village_plains", "minecraft:village_snowy"];
        assert_eq!(allowed(&["village_plains", "minecraft:iglo"], &[]), all);
        assert_eq!(allowed(&["*village*", "minecraft:?ortress"], &["a:lonely"]), ["minecraft:igloo"]);
        assert_eq!(allowed(&["minecraft:igloo|.*", "[am]*:[a-l]*"], &[]), ["minecraft:village_plains", "minecraft:village_snowy"]);
        assert!(world.allowed(&names(&["minecraft:("]), &HashSet::new()).is_err());
    }

    #[test]
    fn a_search_costs_what_the_first_fitting_setting_says() {
        let costs = Costs::new(1, &names(&["minecraft:end*,2", "a:b,9,,", "a:c,-2", "a:d, 2", "a:e", "a:f,1,2", "minecraft:end*,3"]));
        let of = |id: &str| costs.of(id).unwrap();
        assert_eq!((of("minecraft:end_city"), of("a:b"), of("a:c")), (3, 3, -2));
        assert_eq!((of("a:d"), of("a:e"), of("a:f")), (1, 1, 1));
    }

    #[test]
    fn placements_are_those_the_dimension_can_have() {
        let world = world();
        let ids = |structures: &[&str], dimension: &str, only: Option<&[&str]>| {
            let only = only.map(|only| only.iter().map(|id| (*id).to_owned()).collect());
            let placements = world.placements(&names(structures), dimension, only.as_ref());
            placements.into_iter().map(|(set, structures)| (set.id, structures.len())).collect::<Vec<_>>()
        };
        let villages = ["minecraft:village_snowy", "minecraft:village_plains"];
        let (first, second) = (("minecraft:villages".to_owned(), 2), ("a:more_villages".to_owned(), 1));
        assert_eq!(ids(&villages, "minecraft:overworld", None), [first, second.clone()]);
        assert_eq!(ids(&villages, "minecraft:overworld", Some(&["a:more_villages"])), [second]);
        assert_eq!(ids(&villages, "a:snow", None), [("minecraft:villages".to_owned(), 1)]);
        assert!(ids(&["minecraft:fortress", "a:nothing", "a:lonely"], "minecraft:overworld", None).is_empty());
        let (set, _) = &world.placements(&names(&["minecraft:village_plains"]), "minecraft:overworld", None)[0];
        assert_eq!((set.spread.clone(), set.place([-2, 3])), (Spread::Rings, [-23, 0, 57]));
    }
}
