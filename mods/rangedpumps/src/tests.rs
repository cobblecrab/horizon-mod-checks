use std::collections::HashMap;

use mod_api::{ConfigEntry, ConfigFileError, ConfigPath, ConfigStat};

use super::*;

fn read(file: &str) -> serde_json::Value {
    let text = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
    serde_json::from_slice(&text).unwrap()
}

/// Minecraft 26.4.1 asks tags whether a block is solid: water runs through one they leave out.
#[test]
fn a_pump_is_solid() {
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
        assert_eq!(read(&format!("data/minecraft/tags/block/{tag}.json"))["values"], serde_json::json!([PUMP]), "{tag}");
    }
}

/// Every text the code uses is in each language that the original has.
#[test]
fn every_text_exists() {
    let states = [pump::State::Done, pump::State::Redstone, pump::State::Energy, pump::State::Full, pump::State::Working];
    for language in ["en_us", "fr_fr", "hu_hu", "it_it", "ko_kr", "pt_br", "ru_ru", "tr_tr", "zh_cn"] {
        let words = read(&format!("assets/rangedpumps/lang/{language}.json"));
        let names = ["block.rangedpumps.pump", "block.rangedpumps.pump.state", "block.rangedpumps.pump.state_empty"];
        for name in states.map(pump::State::key).into_iter().chain(names) {
            assert!(words[name].is_string(), "{language} {name}");
        }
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
    let files: &'static Files = Box::leak(Box::default());
    let read = |mod_id: &str, text: &str| {
        let config = ConfigFile::from(mod_api::__private::built::ConfigFile {
            mod_id: mod_id.to_owned(),
            kind: ConfigKind::Server,
            file: FILE.to_owned(),
            text: text.to_owned(),
        });
        let refused = contain_phase_refusals(|| loaded(HostSide::Server(&mut StartingHost(files)), &config));
        assert!(refused.is_ok(), "{refused:?}");
        settings::get()
    };
    let _phase = PhaseOwner::scope(ModPhase::Config);
    let near = settings::DEFAULT_TEXT.replace("range = 64", "range = 3").replace("stone\"", "dirt\"");
    let settings = read(MOD_ID, &near);
    assert_eq!((settings.range, settings::block(settings.block).as_deref()), (3, Some("minecraft:dirt")));
    assert!(settings_are_new());
    assert_eq!(read("another_mod", settings::DEFAULT_TEXT).range, 3);
    assert!(files.0.lock().unwrap().is_empty());
    // A wrong file is put right, and kept beside it.
    let wrong = near.replace("range = 3", "range = -3");
    assert_eq!(read(MOD_ID, &wrong).range, 0);
    let saved = |name: &str| String::from_utf8(files.0.lock().unwrap()[name].clone()).unwrap();
    assert_eq!(saved(FILE), near.replace("range = 3", "range = 0"));
    assert_eq!(saved("rangedpumps-server-1.toml.bak"), wrong);
}
