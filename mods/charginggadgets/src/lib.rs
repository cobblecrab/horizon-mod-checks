//! Charging Gadgets for Horizon: a station that burns fuel and charges what you put in it.
//!
//! The rules live in `rules.rs`, `screen.rs` and `words.rs`, so they can be tested. `station.rs` connects them to the
//! game, and this file answers the game's questions.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use mod_api::{
    BlockDropsEvent, BlockEntityEvent, BlockEntityOnLoadEvent, BlockEntityPart, BlockEntityTickEvent, BlockEntityTicksEvent,
    BlockEntityUpdateTagEvent, BlockPart, BlockState, ClientHost, ComponentTypesEvent, Compound, Config, ConfigFile,
    ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, ContainerOpenedEvent, Direction, Flow, GameMode, Hooks,
    Host, HostSide, ITEMS, ItemKey, ItemPart, LevelHost, LevelSide, LoopContext, MenuContainer, MenuPart,
    MenuSlotRulesEvent, MenuStillValidEvent, MirrorEvent, ModContainer, OnBlockPlacedByEvent, PayloadId, PlacementSource, PlayerLoggedInEvent,
    RegisterConfigsEvent, Registrar, RegistrationContext, RotateEvent, Screen, ScreenDrawEvent, ScreenEvent, ScreenTooltipEvent,
    ServerHost, ServerTickEvent, ServerTickPhase, StateForPlacementEvent, Tag, Text, ToClient, TooltipEvent,
    WorldgenHost,
};

use config_file::{Folder, Shared};
use settings::Settings;

#[macro_use]
mod say;
pub mod computer;
pub mod config_file;
pub mod energy_store;
pub mod numbers;
pub mod rules;
pub mod screen;
pub mod settings;
mod station;
pub mod words;

pub use station::{gather, may_sleep, quick_move};

pub const MOD_ID: &str = "charginggadgets";
/// The block and its item.
pub const STATION: &str = "charginggadgets:charging_station";
/// What the block keeps.
pub const KIND: &str = "charginggadgets:charging_station_tile";
/// What the original calls its screen, in every language. Only a screen reader says it.
pub const TITLE: &str = "Charging Station Tile";
pub const MENU: &str = "charginggadgets:charging_station_container";

/// The settings file: one in the config folder for all worlds, or a world's own copy.
const FILE: &str = "charginggadgets-server.toml";

/// The folder of the world being played, told by the mixin `which_world` when its configs load.
static WORLD: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn world_opens(folder: &Path) {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(folder.to_owned());
}

/// The folder with the world's own copy of the settings file, when it has one. Horizon reads it for a mod, but has no
/// way to write it.
fn own_copy() -> Option<PathBuf> {
    let world = WORLD.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let folder = world.join("serverconfig");
    folder.join(FILE).is_file().then_some(folder)
}

/// The folder of a world's own copies.
struct OwnFolder<'a>(&'a Path);

impl Folder for OwnFolder<'_> {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(name)).ok()
    }
    /// The file is written whole or not at all.
    fn write(&self, name: &str, bytes: &[u8]) {
        let (file, part) = (self.0.join(name), self.0.join(format!("{name}.part")));
        if let Err(error) = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, &file)) {
            say!("[{MOD_ID}] couldn't save {}: {error}", file.display());
        }
    }
    fn delete(&self, name: &str) {
        if let Err(error) = std::fs::remove_file(self.0.join(name)) {
            say!("[{MOD_ID}] couldn't delete {name}: {error}");
        }
    }
}

/// A config was read or read again. Every mod hears of every mod's, so this looks whose it is.
fn loaded(host: HostSide, config: &ConfigFile) {
    if config.mod_id != MOD_ID {
        return;
    }
    let files = match &host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    let (settings, checked) = settings::parse(&config.text);
    settings::set(settings);
    let own = own_copy();
    let own = own.as_deref().map(OwnFolder);
    let shared = Shared { mod_id: MOD_ID, files };
    let folder = own.as_ref().map_or(&shared as &dyn Folder, |own| own);
    config_file::put_right(folder, MOD_ID, FILE, &config.text, &checked);
}

/// The way the setting goes to a player's game.
static TELL: OnceLock<ToClient<Settings>> = OnceLock::new();
static ITEM: OnceLock<ItemKey> = OnceLock::new();

/// `stillValid`: 8 blocks from the player's feet to the middle of the station.
pub fn in_reach(pos: [i32; 3], feet: [f64; 3]) -> bool {
    let far: f64 = pos.iter().zip(feet).map(|(at, feet)| (feet - (f64::from(*at) + 0.5)).powi(2)).sum();
    far <= 64.0
}

/// What an item of a station with this inside carries.
pub fn carried(saved: &Compound) -> Compound {
    let power = i32::try_from(energy_store::held(saved)).unwrap_or(i32::MAX);
    Compound::from([(station::POWER.into(), Tag::Int(power))])
}

/// The side that looks at who places it.
fn front(placer: PlacementSource) -> &'static str {
    match placer {
        PlacementSource::Player { yaw, .. } => {
            let quarter = (f64::from(yaw) / 90.0 + 0.5).floor() as i64;
            ["north", "east", "south", "west"][(quarter & 3) as usize]
        }
        PlacementSource::Directional { direction } => match direction {
            Direction::South => "north",
            Direction::West => "east",
            Direction::East => "west",
            _ => "south",
        },
        _ => "south",
    }
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(MOD_ID, ConfigKind::Server, settings::DEFAULT_TEXT));
    }

    fn component_types(&self, _: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.push(station::POWER.to_owned());
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let item = registrar.item_key(STATION);
        registrar.item_part(item, Station);
        let _ = ITEM.set(item);
        let _ = station::BUCKET.set(registrar.item_key("minecraft:bucket"));

        let block = registrar.block_key(STATION);
        let kind = registrar.block_entity_type("charging_station_tile").blocks(&["charging_station"]).build();
        let both = || vec![rules::FUEL, rules::CHARGE];
        registrar.block_container(
            &block,
            ModContainer {
                slots: 2,
                faces: std::array::from_fn(|_| both()),
                inputs: both(),
                outputs: both(),
                menu: Some(MENU.to_owned()),
            },
        );
        energy_store::offer(registrar, &block, &kind, station::limits, station::moved);
        registrar.block_entity_capability_before_game(&ITEMS, &kind, station::slots);
        // Horizon attaches it to the block as well.
        if let Err(error) = registrar.block_entity_part(&kind, Station) {
            say!("[{MOD_ID}] {error:?}");
        }
        registrar.menu_part(MENU, Station);

        let mut payloads = registrar.payload_handlers();
        let settings = PayloadId(format!("{MOD_ID}:settings"));
        let tell = payloads.registrar("1").play_to_client_typed::<Settings>(settings, |told, _| {
            settings::set(told);
            Ok(())
        });
        let _ = TELL.set(tell);
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        loaded(host, event.config);
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        loaded(host, event.config);
        settings::changed_while_playing();
    }

    /// The item's tooltip shows the server's setting.
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        if let (Some(tell), Some(player)) = (TELL.get(), host.player(event.player))
            && let Err(error) = tell.send(host, player, &settings::get())
        {
            say!("[{MOD_ID}] couldn't tell {} the setting: {error:?}", event.name);
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(event.phase, ServerTickPhase::ServerTickEnd { .. })
            && settings::to_tell()
            && let Some(tell) = TELL.get()
            && let Err(error) = tell.send_to_all(host, &settings::get())
        {
            say!("[{MOD_ID}] couldn't tell the players the setting: {error:?}");
        }
    }

    /// Someone who only watches can't open it, as in the original.
    fn container_opened(&self, host: &mut dyn ServerHost, event: &mut ContainerOpenedEvent<'_>) -> Flow {
        let watches = || {
            let player = host.player(event.player)?;
            Some(player.game_mode(host)? == GameMode::Spectator)
        };
        if event.kind == MENU && watches() == Some(true) {
            event.cancelled = true;
            return Flow::Cancel;
        }
        if event.kind == MENU
            && let Some(pos) = event.pos
        {
            station::opens(host, pos);
        }
        Flow::Continue
    }

    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        if level.state_block(event.state) == Some(STATION)
            && let Some(saved) = event.block_entity.and_then(|entity| level.block_entity_data(entity))
            && let Some(drop) = event.drops.iter_mut().find(|drop| Some(&drop.stack.item()) == ITEM.get())
        {
            station::carry(&mut drop.stack, &saved);
        }
        Flow::Continue
    }
}

/// The block, its item, what it keeps and its menu.
struct Station;

#[mod_api::horizon_part]
impl BlockPart for Station {
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        level.state_with_property(event.state, "facing", front(event.context.placer())).map(Some)
    }

    /// The original says nothing about turning, so a structure leaves its direction as it is. Horizon would make it look
    /// north.
    fn rotate(&self, _: &dyn WorldgenHost, event: &mut RotateEvent<'_>) {
        *event.rotated = event.state;
    }

    fn mirror(&self, _: &dyn WorldgenHost, event: &mut MirrorEvent<'_>) {
        *event.mirrored = event.state;
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Station {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    /// Its numbers are there from the moment it's placed, all 0.
    fn block_entity(&self, _: LevelSide<'_>, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        let mut saved = Compound::default();
        rules::complete(&mut saved);
        Some(saved)
    }

    fn block_entity_on_load(&self, host: HostSide, event: &mut BlockEntityOnLoadEvent) {
        if let HostSide::Server(host) = host {
            station::loaded(host, event.entity);
        }
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        station::tick(host, event);
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        Some(event.entity.nbt.clone())
    }

    fn screen(&self, _: &dyn Host, _: &mut ScreenEvent<'_>) -> Option<Screen> {
        Some(screen::layout())
    }

    fn screen_draw(&self, host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        screen::draw(host, event.draw, event.origin, event.data);
    }

    fn screen_tooltip(&self, host: &dyn ClientHost, event: &mut ScreenTooltipEvent<'_>) {
        event.lines.extend(screen::tooltip(host, event.at, event.data).into_iter().flatten());
    }
}

#[mod_api::horizon_part]
impl MenuPart for Station {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container == MenuContainer::Main && !station::takes(host, event.slot, event.stack.item()) {
            event.may_place = false;
        }
    }

    /// For a click. Only the eyes are told here, so this allows it when the feet may be near enough, standing, sneaking
    /// or swimming. The mixin `in_reach` closes the screen in the same tick when they aren't.
    fn menu_still_valid(&self, _: &dyn LoopContext, event: &mut MenuStillValidEvent<'_>) {
        let [x, y, z] = event.eye;
        event.valid = [1.62, 1.27, 0.4].iter().any(|high| in_reach(event.pos, [x, y - high, z]));
    }
}

#[mod_api::horizon_part]
impl ItemPart for Station {
    fn on_block_placed_by(&self, host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
        if let Some(level) = event.placer.and_then(|player| player.entity().level(host)) {
            station::placed(host, level, event.pos, event.stack);
        }
    }

    fn tooltip(&self, _: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        const GREEN: u32 = 0xFF55_FF55;
        let power = station::power(event.stack);
        if power != 0 {
            let words = [power, settings::get().most].map(|number| Text::literal(words::with_suffix(number)));
            event.lines.push((Text::translate("screen.charginggadgets.energy", words.to_vec()), GREEN));
        }
    }
}
