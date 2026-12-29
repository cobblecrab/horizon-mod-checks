use std::collections::HashMap;

use mod_api::testing::{FakeHost, with_mods};
use mod_api::{ConfigEntry, ConfigFileError, ConfigPath, ConfigStat, Tag};

use super::*;

fn read(file: &str) -> serde_json::Value {
    let text = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
    serde_json::from_slice(&text).unwrap()
}

/// Minecraft 26.4.1 asks tags whether a block is solid: water runs through one they leave out.
#[test]
fn a_package_is_solid() {
    for tag in [
        "blocks_dolphin_jump",
        "blocks_fluid_flow",
        "blocks_lava_fire_spread",
        "blocks_motion",
        "blocks_motion_in_heightmap",
        "blocks_motion_in_heightmap_no_leaves",
        "blocks_motion_no_leaves",
        "entities_can_teleport_to",
        "ice_melts_when_destroyed_above",
    ] {
        assert_eq!(read(&format!("data/minecraft/tags/block/{tag}.json"))["values"], serde_json::json!([PACKAGE]), "{tag}");
    }
}

/// Every text the code uses is in the language files, and they have the same names.
#[test]
fn every_text_exists() {
    let words = |language: &str| read(&format!("assets/packingtape/lang/{language}.json"));
    let english = words("en_us");
    for name in ["missing_data", "no_nbt", "unknown_block", "no_item", "contains"] {
        assert!(english[format!("text.packingtape.packaged.{name}")].is_string(), "{name}");
    }
    for name in ["text.packingtape.tape.requires_paper", "text.packingtape.tape.too_big", "item.packingtape.tape"] {
        assert!(english[name].is_string(), "{name}");
    }
}

#[derive(Default)]
struct Files(Mutex<HashMap<String, Vec<u8>>>);

impl mod_api::ConfigFiles for Files {
    fn read(&self, file: &ConfigPath) -> Result<Vec<u8>, ConfigFileError> {
        self.0.lock().unwrap().get(file.as_str()).cloned().ok_or(ConfigFileError::NotFound)
    }
    fn write(&self, file: &ConfigPath, bytes: &[u8]) -> Result<(), ConfigFileError> {
        self.0.lock().unwrap().insert(file.as_str().to_owned(), bytes.to_vec());
        Ok(())
    }
    fn list(&self, _: &ConfigPath, _: Option<&str>, _: u32) -> Result<Vec<ConfigEntry>, ConfigFileError> {
        Ok(vec![])
    }
    fn stat(&self, _: &ConfigPath) -> Result<Option<ConfigStat>, ConfigFileError> {
        Ok(None)
    }
    fn delete(&self, file: &ConfigPath) -> Result<(), ConfigFileError> {
        self.0.lock().unwrap().remove(file.as_str()).map(|_| ()).ok_or(ConfigFileError::NotFound)
    }
}

/// Answers the reads allowed while configs load. Anything else goes to the game's check.
struct StartingHost(&'static Files);
impl Host for StartingHost {}
mod_api::impl_host_areas!(StartingHost, except(config));
impl mod_api::prelude::ConfigHost for StartingHost {
    fn config_files(&self) -> &'static dyn mod_api::ConfigFiles {
        self.0
    }
    fn setting(&self, _: &str, _: &str) -> Option<String> {
        None
    }
}
impl ServerHost for StartingHost {}
mod_api::impl_server_host_areas!(StartingHost);

/// The game's own rule for what a mod may do while configs load, which it otherwise only applies in a real game: a
/// refused call skips the whole hook, and the settings with it.
#[test]
fn the_settings_file_is_read_while_the_game_starts() {
    use mod_api::__private::{ModPhase, PhaseOwner, contain_phase_refusals};
    let _alone = settings::tests::alone();
    settings::set(Settings::DEFAULT);
    let files: &'static Files = Box::leak(Box::default());
    let read = |mod_id: &str, text: &str| {
        let config = ConfigFile::from(mod_api::__private::built::ConfigFile {
            mod_id: mod_id.to_owned(),
            kind: ConfigKind::Server,
            file: FILE.to_owned(),
            text: text.to_owned(),
        });
        let refused =
            contain_phase_refusals(|| loaded(HostSide::Server(&mut StartingHost(files)), &config));
        assert!(refused.is_ok(), "{refused:?}");
        settings::get()
    };
    let _phase = PhaseOwner::scope(ModPhase::Config);
    let three = settings::DEFAULT_TEXT.replace("uses = 8", "uses = 3");
    assert_eq!(read(MOD_ID, &three).uses, 3);
    assert_eq!(read("another_mod", settings::DEFAULT_TEXT).uses, 3);
    assert!(files.0.lock().unwrap().is_empty());
    // A wrong file is put right, and kept beside it.
    let wrong = three.replace("uses = 3", "uses = -3");
    assert_eq!(read(MOD_ID, &wrong).uses, 0);
    let saved = |name: &str| String::from_utf8(files.0.lock().unwrap()[name].clone()).unwrap();
    assert_eq!(saved(FILE), three.replace("uses = 3", "uses = 0"));
    assert_eq!(saved("packingtape-server-1.toml.bak"), wrong);
    // Paper in quotes counts, and the file stays as it was written.
    let quoted = three.replace("paper = true", "paper = \"false\"");
    assert_eq!(read(MOD_ID, &quoted), Settings { uses: 3, paper: false, ..Settings::DEFAULT });
    assert_eq!(saved(FILE), three.replace("uses = 3", "uses = 0"));
    settings::set(Settings::DEFAULT);
}

fn package() -> Package {
    let Tag::Compound(block) = Tag::compound([("id", Tag::String("minecraft:barrel".into()))]) else { panic!() };
    Package { block, kept: Some(Compound::new()), ..Package::default() }
}

fn with_items(test: impl FnOnce(&FakeHost)) {
    let mods = [mod_api::ModEntry::new(MOD_ID, Box::new(Mod))];
    with_mods(mods.into(), || {
        let mut host = FakeHost::new();
        let ids = [TAPE, PACKAGE].map(|id| mod_api::Identifier::parse(id).unwrap());
        host.registries.resolve_items(ids).unwrap();
        test(&host);
    });
}

/// An item's component and what the item says it holds are the same thing.
#[test]
fn an_item_keeps_a_package() {
    with_items(|host| {
        let mut stack = ItemStack::of(game::item(host, PACKAGE).unwrap());
        assert_eq!(held_by(&stack), None);
        fill(&mut stack, package());
        assert_eq!(held_by(&stack), Some(package()));
    });
}

#[test]
fn the_tape_is_in_its_tab_and_the_package_only_in_the_search() {
    with_items(|host| {
        let [tape, package] = [TAPE, PACKAGE].map(|id| ItemStack::of(game::item(host, id).unwrap()));
        let edits = |tab: &str| {
            let (tab, mut edits) = (mod_api::Identifier::parse(tab).unwrap(), vec![]);
            mod_api::dispatch_edit_creative_mode_tab_contents(host, &tab, LogicalSide::Client, false, &mut edits);
            edits
        };
        assert_eq!(edits("minecraft:tools_and_utilities"), [CreativeTabEdit::Append { stack: tape.clone() }]);
        assert_eq!(edits("minecraft:search"), [CreativeTabEdit::InsertAfter { anchor: tape, stack: package }]);
        assert_eq!(edits("minecraft:combat"), []);
    });
}

/// A name from before Minecraft 26.4.1 makes the game leave out the whole list, and every list that uses it.
#[test]
fn a_block_that_is_gone_from_the_game_does_not_break_a_list() {
    let values = read("data/packingtape/tags/block_entity_type/blacklist/multiblock.json")["values"].clone();
    assert_eq!(values, serde_json::json!([{ "id": "minecraft:bed", "required": false }, "minecraft:piston"]));
}
