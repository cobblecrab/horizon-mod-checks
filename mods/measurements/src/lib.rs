//! Measurements for Horizon: a tape measure. Click two blocks and a box shows how far they are apart.
//!
//! A port of Mrbysco's Measurements (MIT). `PORT.md` lists what it does. Everything happens in the player's own game: a server
//! only knows the item.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};

use mod_api::{
    BuildCreativeModeTabContentsEvent, ClientHost, ClientPlayerLoggingInEvent, ClientPlayerLoggingOutEvent, ClientTickPostEvent, Config, ConfigFile,
    ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, Hand, Hooks, HostSide, InteractionResult, ItemKey, ItemPart, ItemStack,
    PlayerTickPostEvent, RegisterConfigsEvent, Registrar, RegistrationContext, RenderLevelStage, RenderLevelStageEvent, SettingChangedEvent, UseOnEvent,
    WorldDepth, WorldText,
};

#[macro_use]
mod say;
pub mod colours;
pub mod config_file;
pub mod drawing;
pub mod page;
mod settings;
pub mod tape;

use tape::{Block, Tape};

pub const ID: &str = "measurements";
pub const ITEM: &str = "measurements:tape_measure";
const FILE: &str = "measurements-client.toml";

/// One for the whole game, as in the original. The game's own drawing asks for it too, which knows nothing of this mod.
static TAPE: LazyLock<Mutex<Tape>> = LazyLock::new(Mutex::default);
/// Whether a box follows the crosshair, for the question that comes every tick.
static FOLLOWS: AtomicBool = AtomicBool::new(false);
/// Whether there may be a line to draw, for the question that comes with every picture.
static LINES: AtomicBool = AtomicBool::new(false);

fn tape() -> MutexGuard<'static, Tape> {
    TAPE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Changes the boxes.
fn change(how: impl FnOnce(&mut Tape)) {
    let mut tape = tape();
    how(&mut tape);
    FOLLOWS.store(tape.follows(), Ordering::Relaxed);
}

/// For `src/mixins/aimed_at.rs`.
pub fn follows() -> bool {
    FOLLOWS.load(Ordering::Relaxed)
}

/// For `src/mixins/aimed_at.rs`: the block under the crosshair as the tick begins.
pub fn aimed_at(block: Option<Block>) {
    tape().aimed_at(block);
}

/// For `src/mixins/box_lines.rs`: the lines of the picture that is being made.
pub fn due_lines(camera: [f64; 3], draw: impl FnMut(drawing::Line)) {
    if LINES.swap(false, Ordering::Relaxed) {
        tape().due().map(|line| line.pulled(camera)).for_each(draw);
    }
}

/// `Player.isHolding`.
fn holding(host: &dyn ClientHost) -> bool {
    [Hand::Main, Hand::Off].into_iter().any(|hand| host.local_held_stack(hand).is_some_and(|stack| stack.item().id(host) == ITEM))
}

/// `TapeItem`.
struct TapeMeasure;

#[mod_api::horizon_part]
impl ItemPart for TapeMeasure {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Client(host) = host else { return None };
        if host.local_player()?.entity().is_shift_key_down(host) == Some(true) {
            change(Tape::undo);
            return Some(InteractionResult::Success);
        }
        change(|tape| tape.click(event.pos, host.dimension(), &settings::now()));
        // Without a swing, and the other hand doesn't get its turn.
        Some(InteractionResult::Fail)
    }
}

fn load_config(host: HostSide, config: &ConfigFile) {
    if config.mod_id != ID || config.kind != ConfigKind::Client {
        return;
    }
    let checked = settings::load(&config.text);
    page::settings_read();
    let files = match host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    config_file::put_right(&config_file::Shared { mod_id: ID, files }, ID, FILE, &config.text, &checked);
}

#[derive(Default)]
pub struct Measurements {
    item: OnceLock<ItemKey>,
}

#[mod_api::horizon_mod]
impl Hooks for Measurements {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let key = registrar.item_key(ITEM);
        registrar.item_part(key, TapeMeasure);
        let _ = self.item.set(key);
        page::register(registrar);
    }

    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(ID, ConfigKind::Client, settings::TEXT));
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        load_config(host, event.config);
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        load_config(host, event.config);
    }

    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID {
            page::changed(host, event.key);
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        page::show(host);
    }

    fn build_creative_mode_tab_contents(&self, _: &mut dyn ClientHost, event: &mut BuildCreativeModeTabContentsEvent<'_>) {
        if event.tab == "minecraft:tools_and_utilities"
            && let Some(key) = self.item.get()
        {
            event.items.push(ItemStack::of(*key));
        }
    }

    fn client_player_logging_in(&self, _: &mut dyn ClientHost, _: &mut ClientPlayerLoggingInEvent) {
        change(|tape| tape.boxes.clear());
    }

    fn client_player_logging_out(&self, _: &mut dyn ClientHost, _: &mut ClientPlayerLoggingOutEvent) {
        change(|tape| tape.boxes.clear());
    }

    fn player_tick_post(&self, host: HostSide, event: &mut PlayerTickPostEvent) {
        if let HostSide::Client(host) = host
            && host.local_player() == Some(event.player)
        {
            let holding = holding(host);
            change(|tape| tape.tick(holding));
        }
    }

    fn render_level_stage(&self, host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        if event.stage != RenderLevelStage::AfterTranslucentBlocks {
            return;
        }
        let holding = holding(host);
        let numbers = tape().draw(holding, host.dimension(), event.view.camera, &settings::now());
        LINES.store(true, Ordering::Relaxed);
        for number in numbers {
            // Horizon lifts a text by 4.5 of its dots, and its dots are 0.025 of a block.
            let [x, y, z] = number.top;
            let at = [x, y - f64::from(number.dot) * 4.5, z];
            let text = WorldText::new(at, number.text, number.colour, WorldDepth::ThroughWalls).scale(number.dot / 0.025);
            let _ = event.draw.text(&text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::__private::{ModPhase, PhaseOwner, contain_phase_refusals};
    use mod_api::{ConfigEntry, ConfigFileError, ConfigPath, ConfigStat};

    /// The game's own rule for what a mod may do while settings load, which it otherwise only applies in a real game: a
    /// refused call skips the whole hook, and the settings with it.
    #[test]
    fn the_settings_file_is_read_while_the_game_starts() {
        let read = |mod_id: &str, text: &str| {
            let config = ConfigFile::from(mod_api::__private::built::ConfigFile {
                mod_id: mod_id.to_owned(),
                kind: ConfigKind::Client,
                file: FILE.to_owned(),
                text: text.to_owned(),
            });
            let refused = contain_phase_refusals(|| load_config(HostSide::Server(&mut StartingHost), &config));
            assert!(refused.is_ok(), "{refused:?}");
            settings::now().line_width_far
        };
        let _phase = PhaseOwner::scope(ModPhase::Config);
        let more = settings::TEXT.replace("lineWidthMax = 2", "lineWidthMax = 8");
        assert_eq!(read("another_mod", &more), 2);
        assert_eq!(read(ID, &more), 8);
        assert_eq!(read(ID, settings::TEXT), 2);
    }

    /// Answers the read allowed while settings load. Anything else goes to the game's check.
    struct StartingHost;
    impl mod_api::Host for StartingHost {}
    mod_api::impl_host_areas!(StartingHost, except(config));
    /// A file that is right is never touched.
    struct NoFiles;
    impl mod_api::ConfigFiles for NoFiles {
        fn read(&self, _: &ConfigPath) -> Result<Vec<u8>, ConfigFileError> {
            unreachable!()
        }
        fn write(&self, _: &ConfigPath, _: &[u8]) -> Result<(), ConfigFileError> {
            unreachable!()
        }
        fn list(&self, _: &ConfigPath, _: Option<&str>, _: u32) -> Result<Vec<ConfigEntry>, ConfigFileError> {
            unreachable!()
        }
        fn stat(&self, _: &ConfigPath) -> Result<Option<ConfigStat>, ConfigFileError> {
            unreachable!()
        }
        fn delete(&self, _: &ConfigPath) -> Result<(), ConfigFileError> {
            unreachable!()
        }
    }
    impl mod_api::prelude::ConfigHost for StartingHost {
        fn config_files(&self) -> &'static dyn mod_api::ConfigFiles {
            &NoFiles
        }
        fn setting(&self, _: &str, _: &str) -> Option<String> {
            None
        }
    }
    impl mod_api::ServerHost for StartingHost {}
    mod_api::impl_server_host_areas!(StartingHost);
}
