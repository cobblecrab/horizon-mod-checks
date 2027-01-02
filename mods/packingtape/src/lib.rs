//! Packing Tape for Horizon: pack a block with everything in it, and take it with you.
//!
//! The rules live in `rules.rs` and `contents.rs`, free of game types, so they can be tested. `game.rs` connects them
//! to the game, and this file answers the game's questions.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};

use mod_api::{
    BlockDropsEvent, BlockEntityCollectComponentsEvent, BlockEntityEvent, BlockEntityOnLoadEvent, BlockEntityPart,
    BlockEntityUpdateTagEvent, BlockPart, ClientHost, CloneItemStackEvent, ComponentTypesEvent, Compound, Config,
    ConfigFile, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, CreativeTabEdit,
    EditCreativeModeTabContentsEvent, Flow, Hand, Hooks, Host, HostSide, InteractionResult,
    InventoryTickEvent, ItemBarEvent, ItemKey, ItemPart, ItemStack, LevelHost, LevelSide, LogicalSide, OnBlockPlacedByEvent,
    OnDestroyedByPlayerEvent, PayloadId, PlayerLoggedInEvent, PrepareBlockCraftEvent, RegisterConfigsEvent, Registrar, RegistrationContext,
    ServerHost, ServerTickEvent, ServerTickPhase, Tag, Text, ToClient, TooltipEvent, UseItemOnBlockEvent, UseItemOnEvent,
    UseOnEvent, UsePhase,
};

use config_file::{Folder, Shared};
use contents::Package;
use game::{Level, Used};
use rules::{PACKAGE, World};
use settings::Settings;

#[macro_use]
mod say;
pub mod apart;
pub mod config_file;
pub mod contents;
mod game;
pub mod rules;
pub mod settings;

pub const MOD_ID: &str = "packingtape";
pub const TAPE: &str = "packingtape:tape";

/// The settings file: one in the config folder for all worlds, or a world's own copy.
const FILE: &str = "packingtape-server.toml";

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

/// The way the settings go to a player's game.
static TELL: OnceLock<ToClient<Settings>> = OnceLock::new();
static PACKAGE_ITEM: RwLock<Option<ItemKey>> = RwLock::new(None);

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(MOD_ID, ConfigKind::Server, settings::DEFAULT_TEXT));
    }

    fn component_types(&self, _: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.push(contents::COMPONENT.to_owned());
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let tape = registrar.item_key(TAPE);
        registrar.item_part(tape, Tape);
        let item = registrar.item_key(PACKAGE);
        registrar.item_part(item, Wrapped);
        *PACKAGE_ITEM.write().unwrap_or_else(|e| e.into_inner()) = Some(item);
        // Horizon attaches it to the block as well.
        let kind = registrar.block_entity_type("packaged_block").blocks(&["packaged_block"]).build();
        if let Err(error) = registrar.block_entity_part(&kind, Wrapped) {
            say!("[{MOD_ID}] {error:?}");
        }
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

    /// The tape works, and is shown, by the server's settings.
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        if let (Some(tell), Some(player)) = (TELL.get(), host.player(event.player))
            && let Err(error) = tell.send(host, player, &settings::get())
        {
            say!("[{MOD_ID}] couldn't tell {} the settings: {error:?}", event.name);
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(event.phase, ServerTickPhase::ServerTickEnd { .. })
            && settings::to_tell()
            && let Some(tell) = TELL.get()
            && let Err(error) = tell.send_to_all(host, &settings::get())
        {
            say!("[{MOD_ID}] couldn't tell the players the settings: {error:?}");
        }
    }

    /// The tape is in Tools & Utilities. The package is only in the search, right after it.
    fn edit_creative_mode_tab_contents(&self, host: &dyn Host, event: &mut EditCreativeModeTabContentsEvent<'_>) {
        let (Some(tape), Some(package)) = (game::item(host, TAPE), game::item(host, PACKAGE)) else {
            return;
        };
        let (tape, package) = (ItemStack::of(tape), ItemStack::of(package));
        match event.tab.to_string().as_str() {
            "minecraft:tools_and_utilities" => event.edits.push(CreativeTabEdit::Append { stack: tape }),
            "minecraft:search" => event.edits.push(CreativeTabEdit::InsertAfter { anchor: tape, stack: package }),
            _ => {}
        }
    }

    /// A player's own game says at once that a package was used, so that the arm swings and nothing is placed. The
    /// server does the rest.
    fn use_item_on_block(&self, host: HostSide, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        let click = event.click;
        if click.side != LogicalSide::Client || event.phase != UsePhase::Block {
            return Flow::Continue;
        }
        let HostSide::Client(host) = host else {
            return Flow::Continue;
        };
        let level = host.player(click.player).and_then(|player| player.entity().level(host));
        let state = level.and_then(|level| level.block_state(host, click.pos));
        if state.and_then(|state| game::block_of(host, state)).is_none_or(|block| block.id != PACKAGE) {
            return Flow::Continue;
        }
        *event.cancellation_result = InteractionResult::Success;
        event.cancelled = true;
        Flow::Cancel
    }

    /// Horizon only gets to the mixin `rolls_by_crafter` when a mod listens to this. It can't do the work here: Horizon refuses a
    /// roll from a mod that wears out and says nothing about stacking, which is what Java gives. Never listen to
    /// `prepare_item_craft_result`, and put no mixin in it either: then Shift makes only one of whatever a player crafts.
    fn prepare_block_craft(&self, _: &mut dyn ServerHost, _: &mut PrepareBlockCraftEvent<'_>) {}

    /// A package that a piston, water or a command breaks: Horizon doesn't ask then what it holds.
    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        if level.state_block(event.state) != Some(PACKAGE) {
            return Flow::Continue;
        }
        let item = *PACKAGE_ITEM.read().unwrap_or_else(|e| e.into_inner());
        let held = event.block_entity.and_then(|entity| level.block_entity_data(entity));
        let held = held.as_ref().map(Package::dropped).unwrap_or_default();
        for drop in event.drops.iter_mut().filter(|drop| Some(drop.stack.item()) == item) {
            put_on(&mut drop.stack, &held);
        }
        Flow::Continue
    }
}

/// What a command puts in a package, read as Java does. Horizon asks a mod only when a chunk is loaded.
pub fn typed(host: &dyn Host, data: &mut Tag) {
    if let Tag::Compound(all) = data {
        Package::loaded(all, |block| game::whole(host, block));
    }
}

fn held_by(stack: &ItemStack) -> Option<Package> {
    Package::in_item(stack.components()?.as_nbt())
}

fn fill(stack: &mut ItemStack, package: Package) {
    put_on(stack, &package.component());
}

fn put_on(stack: &mut ItemStack, components: &Compound) {
    if let Err(error) = stack.apply_components(components) {
        say!("[{MOD_ID}] couldn't put the contents in a package: {error:?}");
    }
}

struct Tape;

#[mod_api::horizon_part]
impl ItemPart for Tape {
    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        match host {
            HostSide::Client(host) => {
                let player = host.player(event.player)?;
                let state = player.entity().level(host)?.block_state(host, event.pos)?;
                if !game::keeps_something(host, state) {
                    return None;
                }
                let has_paper = || {
                    let off_hand = host.living(player.entity()).and_then(|living| living.hand_item(host, Hand::Off));
                    let all = player.inventory(host).unwrap_or_default().into_iter().chain(off_hand);
                    all.into_iter().any(|stack| game::is_paper(host, &stack))
                };
                if player.is_creative(host) != Some(true) && settings::get().paper && !has_paper() {
                    let _ = host.show_action_bar(game::needs_paper());
                    return Some(InteractionResult::Fail);
                }
                Some(InteractionResult::Success)
            }
            HostSide::Server(host) => {
                let player = host.player(event.player)?;
                let state = player.entity().level(host)?.block_state(host, event.pos)?;
                if !game::keeps_something(host, state) {
                    return None;
                }
                match game::use_tape(host, player, event.hand, event.stack, event.pos) {
                    // In single player nobody else swings the arm.
                    Used::Done if player.is_singleplayer_owner(host) => Some(InteractionResult::SuccessServer),
                    Used::Done => Some(InteractionResult::Success),
                    Used::Nothing => None,
                    Used::Failed => Some(InteractionResult::Fail),
                }
            }
        }
    }

    /// The bar follows the setting as it is now, not as it was when the roll was first used. A roll that got its damage
    /// from a command, without a highest damage, has none in Java either.
    fn item_bar(&self, _: &dyn ClientHost, event: &mut ItemBarEvent<'_>) {
        if event.bar.is_some() {
            *event.bar = rules::bar(event.stack.damage(), settings::get().uses);
        }
    }
}

/// The package: the block, its item and what the block keeps.
struct Wrapped;

#[mod_api::horizon_part]
impl BlockPart for Wrapped {
    /// With any item in the hand, or none.
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let player = host.player(event.click.player)?;
        let level = player.entity().level(host)?;
        let sneaks = player.entity().is_shift_key_down(host).unwrap_or(false);
        let is_operator = player.can_use_game_master_blocks(host).unwrap_or(false);
        if rules::unpack(&mut Level { host, level }, event.click.pos, sneaks, is_operator) {
            return Some(InteractionResult::Success);
        }
        say!("[{MOD_ID}] The packaged block does not contain valid data");
        Some(InteractionResult::Consume)
    }

    fn clone_item_stack(&self, host: &dyn Host, event: &mut CloneItemStackEvent<'_>) -> Option<ItemStack> {
        game::item(host, if event.include_data { PACKAGE } else { TAPE }).map(ItemStack::of)
    }

    /// Broken in creative, a package with something in it drops too.
    fn on_destroyed_by_player(
        &self,
        host: &mut dyn ServerHost,
        event: &mut OnDestroyedByPlayerEvent<'_>,
    ) -> Option<bool> {
        let player = host.player(event.player)?;
        if player.is_creative(host) != Some(true) {
            return None;
        }
        let level = player.entity().level(host)?;
        let world = Level { host, level };
        let package = Package::in_world(&world.saved(event.pos))?;
        let block = world.known(&package.block)?;
        if world.is_air(&block) {
            return None;
        }
        let mut stack = ItemStack::of(game::item(host, PACKAGE)?);
        fill(&mut stack, package);
        let [x, y, z] = event.pos.map(f64::from);
        if let Err(error) = level.spawn_item(host, x, y, z, stack, 10) {
            say!("[{MOD_ID}] couldn't drop a package: {error:?}");
        }
        None
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Wrapped {
    /// Java always writes `components`.
    fn block_entity(&self, _: LevelSide, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        Some([("components".into(), Tag::Compound(Compound::new()))].into())
    }

    fn block_entity_collect_components(&self, event: &mut BlockEntityCollectComponentsEvent<'_>) -> Option<Compound> {
        Some(Package::dropped(&event.entity.nbt))
    }

    /// A package with a block that the game doesn't know, such as of a mod that was taken out, is empty from now on.
    fn block_entity_on_load(&self, host: HostSide, event: &mut BlockEntityOnLoadEvent) {
        let HostSide::Server(host) = host else { return };
        let Some(mut saved) = event.entity.data(host) else { return };
        if !Package::loaded(&mut saved, |block| game::whole(host, block)) {
            return;
        }
        if let Err(error) = event.entity.replace_data_quiet(host, saved) {
            say!("[{MOD_ID}] couldn't empty a package: {error:?}");
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        Some(event.entity.nbt.clone())
    }
}

#[mod_api::horizon_part]
impl ItemPart for Wrapped {
    /// The block takes over what the item holds, and which way it has to face.
    fn on_block_placed_by(&self, host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
        let Some(player) = event.placer else { return };
        let entity = player.entity();
        let Some(level) = entity.level(host) else {
            return;
        };
        let Some(mut package) = held_by(event.stack) else {
            return;
        };
        if entity.is_shift_key_down(host) == Some(false) {
            package.facing = entity.view_vector(host).map(|look| rules::opposite(rules::nearest(look)).to_owned());
            package.horizontal = entity.direction(host).map(|direction| rules::opposite(direction).to_owned());
        }
        Level { host, level }.keep(event.pos, package);
    }

    /// The same for a package that a player carries.
    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        let Some(all) = event.stack.components() else { return };
        let Some(all) = Package::loaded_item(all.as_nbt(), |block| game::whole(host, block)) else { return };
        let slot = match event.slot {
            -106 => rules::OFF_HAND,
            armour @ 100..=103 => armour as u32 - 64,
            slot => slot as u32,
        };
        let mut stack = event.stack.clone();
        let done = stack.set_components(all).is_ok()
            && host
                .players()
                .acting_player()
                .is_some_and(|player| player.update_inventory_slot(host, slot, stack).is_ok());
        if !done {
            say!("[{MOD_ID}] couldn't put a package right in slot {slot}");
        }
    }

    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let words = |key: &str, of| Text::translate(format!("text.packingtape.packaged.{key}"), of);
        let id = |key: &str, id: String| vec![words(key, vec![]), Text::literal(format!("  {id}"))];
        let state = held_by(event.stack).and_then(|package| host.block_state_from_nbt(&package.block));
        let lines = match state.and_then(|state| Some((state, game::block_of(host, state)?.id))) {
            None => vec![words("missing_data", vec![words("no_nbt", vec![])])],
            Some((_, name)) if name == "minecraft:air" => id("unknown_block", name),
            Some((state, name)) => {
                let air = game::item(host, "minecraft:air");
                let item = host.block_item(state.block()).filter(|item| Some(*item) != air);
                let item = item.or_else(|| game::item(host, &name));
                match item.and_then(|item| host.hover_name_text(&ItemStack::of(item)).ok()) {
                    Some(name) => vec![words("contains", vec![name])],
                    None => id("no_item", name),
                }
            }
        };
        event.lines.extend(lines.into_iter().map(|line| (line, u32::MAX)));
    }
}

#[cfg(test)]
mod tests;
