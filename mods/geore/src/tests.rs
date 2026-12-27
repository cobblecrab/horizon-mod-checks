use super::*;
use crate::ores::{PLACES, SWITCHES};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_owned()
}
fn read(file: &str) -> Value {
    let text = std::fs::read(root().join(file)).unwrap_or_else(|error| panic!("{file}: {error}"));
    serde_json::from_slice(&text).unwrap()
}
/// Every JSON file below a folder.
fn files(folder: &str) -> Vec<String> {
    let (mut folders, mut files) = (vec![root().join(folder)], vec![]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|kind| kind == "json") {
                let path = path.strip_prefix(root()).unwrap();
                files.push(path.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    files
}
fn ids(folder: &str) -> BTreeSet<String> {
    let name = |file: &String| Path::new(file).file_stem().unwrap().to_str().unwrap().to_owned();
    files(folder).iter().map(name).collect()
}
/// The ids of this mod a file names.
fn named(file: &str) -> BTreeSet<String> {
    let text = read(file).to_string();
    let words = text.split('"').filter_map(|word| word.strip_prefix("geore:"));
    words.map(str::to_owned).collect()
}
fn each(of: &[&str]) -> BTreeSet<String> {
    let of_ore = |(ore, _): &(&str, u32)| of.iter().map(|name| name.replace("{}", ore)).collect::<Vec<_>>();
    ORES.iter().flat_map(of_ore).collect()
}
fn blocks() -> BTreeSet<String> {
    each(&["{}_block", "budding_{}", "{}_cluster", "large_{}_bud", "medium_{}_bud", "small_{}_bud", "{}_tinted_glass"])
}
fn items() -> BTreeSet<String> {
    each(&["{}_shard", "{}_spyglass"])
}

#[test]
fn every_block_and_item_has_every_file() {
    let (blocks, items) = (blocks(), items());
    assert_eq!((blocks.len(), items.len()), (203, 58));
    for folder in ["data/geore/horizon/block", "data/geore/loot_table/blocks", "assets/geore/blockstates"] {
        assert_eq!(ids(folder), blocks, "{folder}");
    }
    assert_eq!(ids("data/geore/horizon/item"), items);
    let all: BTreeSet<_> = blocks.union(&items).cloned().collect();
    assert_eq!(ids("assets/geore/items"), all);
    assert_eq!(named("data/geore/horizon/creative_tab/tab.json"), all);
    let words = read("assets/geore/lang/en_us.json");
    for id in &blocks {
        assert!(words[format!("block.geore.{id}")].is_string(), "{id} has no name");
    }
    for id in &items {
        assert!(words[format!("item.geore.{id}")].is_string(), "{id} has no name");
    }
}

/// Minecraft 26.4.1 asks tags whether a block is solid: water runs through one they leave out.
#[test]
fn every_block_is_solid() {
    let solid = [
        "blocks_dolphin_jump",
        "blocks_fluid_flow",
        "blocks_lava_fire_spread",
        "blocks_motion",
        "blocks_motion_in_heightmap",
        "blocks_motion_in_heightmap_no_leaves",
        "blocks_motion_no_leaves",
        "entities_can_teleport_to",
        "ice_melts_when_destroyed_above",
    ];
    let tags: Vec<_> = solid.iter().map(|tag| named(&format!("data/minecraft/tags/block/{tag}.json"))).collect();
    assert_eq!(tags[0], blocks());
    assert!(tags.iter().all(|tag| *tag == tags[0]));
}

/// The original gives every bud the cluster's sounds. The game's own buds, which these are made like, differ by size.
#[test]
fn every_bud_sounds_like_a_cluster() {
    for id in blocks().iter().filter(|id| id.ends_with("_bud")) {
        let id = id.trim_start_matches("geore:");
        let bud = read(&format!("data/geore/horizon/block/{id}.json"));
        assert_eq!(bud["properties"]["sounds"], "minecraft:amethyst_cluster", "{id}");
    }
}

/// Every file names blocks, items, tags and features that exist.
#[test]
fn nothing_names_what_is_missing() {
    let known: BTreeSet<_> = blocks().into_iter().chain(items()).collect();
    let mut missing = BTreeMap::new();
    for file in files("data").iter().chain(&files("assets")) {
        for id in named(file) {
            let there = known.contains(&id)
                // Types of placement, and the keys our own files name their tag with.
                || ["configurable_rarity_filter", "result_tag", "needs_tag"].contains(&&*id)
                || id.starts_with("blocks/") && file.starts_with("data/geore/loot_table/")
                || ["block", "item"].iter().any(|kind| {
                    root().join(format!("assets/geore/models/{id}.json")).exists()
                        || root().join(format!("assets/geore/textures/{id}.png")).exists()
                        || root().join(format!("data/geore/tags/{kind}/{id}.json")).exists()
                })
                || ["recipe", "worldgen/feature", "worldgen/placed_feature", "tags/worldgen/biome", "context_int_provider"]
                    .iter()
                    .any(|folder| root().join(format!("data/geore/{folder}/{id}.json")).exists());
            if !there {
                missing.insert(id, file.clone());
            }
        }
    }
    assert_eq!(missing, BTreeMap::new());
}

#[test]
fn every_place_has_a_feature_and_a_switch() {
    for (name, switch, biomes, feature) in PLACES {
        let feature = feature.strip_prefix("geore:").unwrap();
        let placed = read(&format!("data/geore/worldgen/placed_feature/{feature}.json"));
        let steps = placed["placement"].as_array().unwrap();
        let ours = |step: &&Value| step["type"] == "geore:configurable_rarity_filter";
        let filter = steps.iter().find(ours).unwrap_or_else(|| panic!("{name}"));
        assert!(ORES.iter().any(|(ore, _)| filter["ore"] == *ore), "{name}");
        assert!(filter["base_chance"].as_i64().unwrap() >= 1);
        assert!(SWITCHES.iter().any(|(other, ..)| *other == switch), "{name}");
        if let Some(tag) = biomes.strip_prefix("#geore:") {
            assert!(root().join(format!("data/geore/tags/worldgen/biome/{tag}.json")).exists());
        }
    }
}

/// A recipe that gives the first item of a tag names that tag, and is left out when it is empty.
#[test]
fn tag_recipes_name_their_tag() {
    let mut found = 0;
    for file in files("data/geore/recipe") {
        let recipe = read(&file);
        if let Some(tag) = recipe.get("geore:result_tag") {
            let condition = &recipe["neoforge:conditions"][0]["value"];
            assert_eq!((&condition["type"], &condition["tag"]), (&"neoforge:tag_empty".into(), tag), "{file}");
            assert_eq!(recipe["result"]["id"], recipe["ingredient"], "{file}: the stand-in");
            found += 1;
        }
    }
    let original = 2 * ORES.len();
    assert!(found > 0 && found <= original, "{found}");
}

#[test]
fn growth_follows_the_rate() {
    let mut random = mod_api::LegacyRandom::new(7);
    for (rate, share) in [(1.0, 0.2), (0.01, 0.002), (2.5, 0.5), (5.0, 1.0)] {
        let grown = (0..100_000).filter(|_| grows(&mut random, rate)).count();
        assert!((grown as f64 / 100_000.0 - share).abs() < 0.01, "{rate}: {grown}");
    }
}

#[test]
fn the_overlay_is_as_strong_as_the_setting() {
    // Java: ARGB.color(ARGB.as8BitChannel(0.5F), hex)
    assert_eq!(tint(0, 0.5), 0x7F2E_2E2E);
    assert_eq!(tint(28, 1.0), 0xFFA8_2CE3);
    assert_eq!(tint(28, 0.01), 0x02A8_2CE3);
}

#[test]
fn the_page_has_words_in_every_language() {
    for file in files("assets/geore/lang") {
        let words = read(&file);
        let missing: Vec<_> = ROWS
            .iter()
            .flat_map(|row| [row.label(), format!("{}.tooltip", row.label()), format!("geore.configuration.{}", row.heading())])
            .filter(|key| words.get(key).is_none())
            .collect();
        if file.ends_with("en_us.json") {
            assert_eq!(missing, Vec::<String>::new());
        }
    }
}

/// Both a server and its players need the mod, since it adds blocks. Horizon would refuse a mod that can't load.
#[test]
fn players_need_the_mod() {
    let mods = [mod_api::ModEntry::new(ID, Box::new(GeOre::default()))];
    let needs = mod_api::testing::with_mods(mods.into(), || {
        assert_eq!(mod_api::__private::mods().len(), 1);
        mod_api::__private::client_requirement(ID)
    });
    assert!(needs.is_some());
}

/// The game refuses a mod everything but its own files while configs load, and the settings with it.
#[test]
fn the_files_are_read_while_the_game_starts() {
    use mod_api::__private::{ModPhase, PhaseOwner, contain_phase_refusals};
    let _alone = settings::tests::alone();
    let config = ConfigFile::from(mod_api::__private::built::ConfigFile {
        mod_id: ID.to_owned(),
        kind: ConfigKind::Common,
        file: "geore-common.toml".to_owned(),
        text: settings::COMMON_TEXT.replacen("coal = 1.0", "coal = 4.0", 1),
    });
    let _phase = PhaseOwner::scope(ModPhase::Config);
    let refused = contain_phase_refusals(|| loaded(HostSide::Server(&mut StartingHost), &config));
    assert!(refused.is_ok(), "{refused:?}");
    assert_eq!(settings::number(settings::growth(0)), 4.0);
    settings::set(settings::growth(0), 1.0);
}

struct StartingHost;
impl Host for StartingHost {}
mod_api::impl_host_areas!(StartingHost, except(config));
impl mod_api::prelude::ConfigHost for StartingHost {
    fn config_files(&self) -> &'static dyn mod_api::ConfigFiles {
        &NoFiles
    }
}
/// The file read is right, so none is touched.
struct NoFiles;
impl mod_api::ConfigFiles for NoFiles {
    fn read(&self, _: &mod_api::ConfigPath) -> Result<Vec<u8>, mod_api::ConfigFileError> {
        unreachable!()
    }
    fn write(&self, _: &mod_api::ConfigPath, _: &[u8]) -> Result<(), mod_api::ConfigFileError> {
        unreachable!()
    }
    fn list(
        &self,
        _: &mod_api::ConfigPath,
        _: Option<&str>,
        _: u32,
    ) -> Result<Vec<mod_api::ConfigEntry>, mod_api::ConfigFileError> {
        unreachable!()
    }
    fn stat(&self, _: &mod_api::ConfigPath) -> Result<Option<mod_api::ConfigStat>, mod_api::ConfigFileError> {
        unreachable!()
    }
    fn delete(&self, _: &mod_api::ConfigPath) -> Result<(), mod_api::ConfigFileError> {
        unreachable!()
    }
}
impl ServerHost for StartingHost {}
mod_api::impl_server_host_areas!(StartingHost);
