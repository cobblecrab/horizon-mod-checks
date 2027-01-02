//! FramedBlocks for Horizon: 253 shapes that take on the look of any other block, and what makes and changes them.
//!
//! A port of XFactHD's FramedBlocks (LGPL-3.0). `PORT.md` says what is ported how.
use mod_api::{
    AddSectionGeometryEvent, ItemTintSourceEvent, RegisterItemTintSourcesEvent, BlockAnimateTickEvent, BlocksEvent, ClientHost, ClientLevelUnloadEvent, ComponentTypesEvent, Flow, Hooks, HostSide, LevelTickPostEvent, LogicalSide, UseItemOnBlockEvent, UsePhase, Registrar, RegistrationContext, StandaloneModelsEvent, TagsUpdatedEvent,
    ClientTickPostEvent, GuiLayerDrawEvent, InputKeyEvent, MouseScrollingEvent, RegisterGuiLayersEvent, Host, ItemTooltipEvent, LeftClickBlockEvent, PlayLevelSoundAtEntityEvent, RightClickBlockEvent, PlayLevelSoundAtPositionEvent, ServerHost, ServerStoppedEvent,
    DatapackSyncEvent, RecipesReceivedEvent, RenderFramePreEvent, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent,
    ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, ScreenRenderPreEvent, SubmitCustomGeometryEvent, BlockHighlightEvent, RenderLevelStageEvent, ServerTickEvent, ServerTickPhase,
    Config, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, PlayerLoggedInEvent, RegisterConfigsEvent, SettingChangedEvent,
    BlockDropsEvent, BreakBlockEvent, LevelHost, LevelRef, PlayerRef, LootConditionEvent, LootDropsEvent, LootFunctionEvent,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether `player` ticks now, in `level`: with regions on, somebody whom another region holds is only half there, without an inventory.
fn ticks_here(host: &dyn Host, player: PlayerRef, level: LevelRef) -> bool {
    player.entity().level(host) == Some(level) && player.selected_slot(host).is_some()
}

#[macro_use]
mod say;
mod bent;
mod carried;
mod choose;
pub mod blueprint;
mod acts;
pub mod applicator;
mod applicator_screen;
pub mod blocks;
pub mod camo;
mod config_file;
mod cuttings;
pub mod crafting;
pub mod cut;
pub mod draw;
mod entity;
pub mod fluid;
mod frame;
pub mod ghost;
pub mod chest;
mod giving;
mod halves;
mod joined;
mod long;
pub mod like;
pub mod held;
pub mod insides;
pub mod loot;
pub mod outline;
pub mod overlays;
mod page;
pub mod pictures;
pub mod place;
pub mod quick;
pub mod rails;
mod settings;
pub mod banner;
mod moving;
pub mod sign;
mod sign_screen;
mod tank;
mod sparks;
pub mod structures;
pub mod states;
pub mod steady;
mod roller;
mod potted;
pub mod powered_saw;
mod powered_screen;
pub mod saw;
mod saw_screen;
pub mod saw_window;
pub mod signs;
mod table;
pub mod tools;
pub mod tables;
#[cfg(feature = "jei")]
mod filling;
#[cfg(feature = "jei")]
mod viewer;

/// For `mixins/told_by_data.rs` and `mixins/told_by_setblock.rs`. `telling` and `as_read` too.
pub use entity::{as_read, told, telling};
pub use page::world_opens;
/// For `mixins/only_players.rs`: `FramedPressurePlateBlock.getSignalStrength` of the obsidian set.
pub fn only_players_press(state: mod_api::BlockState) -> bool {
    states::known(state).is_some_and(|(number, _)| tables::tables().blocks[usize::from(number)].id.ends_with("obsidian_pressure_plate"))
}

/// For `mixins/goes_anywhere.rs`.
pub use choose::goes_anywhere;

/// Whether this is a state of one of the mod's blocks.
pub fn is_ours(state: mod_api::BlockState) -> bool {
    states::number(state.block()).is_some()
}
/// For `mixins/hit_by_tool.rs`.
pub use entity::left_click_does;
/// For `mixins/roller_tip.rs`.
pub use roller::ROLLER;

pub const ID: &str = "framedblocks";

/// What the original's items and blocks keep on an item.
const COMPONENTS: [&str; 16] = [
    "camo_list", "frame_config", "blueprint_data", "framed_map", "collapsible_block", "collapsible_copycat_block", "potted_flower", "target_color",
    "adjustable_double_block", "tank_contents", "wrench_mode", "retain_camo", "block_overlay", "paint_roller_contents", "applicator_content",
    "applicator_config",
];

#[derive(Default)]
struct Mod {
    /// Another window lies over the screen.
    covered: AtomicBool,
}

/// The first that does something with it.
fn first<const N: usize>(all: [&dyn Fn() -> Flow; N]) -> Flow {
    if all.into_iter().any(|one| one() == Flow::Cancel) { Flow::Cancel } else { Flow::Continue }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        states::know(registrar);
        draw::own::know(registrar);
        entity::register(registrar);
        acts::register(registrar);
        choose::register(registrar);
        tools::register(registrar);
        blueprint::register(registrar);
        rails::register(registrar);
        sparks::know(registrar);
        overlays::register(registrar);
        roller::register(registrar);
        applicator::register(registrar);
        sign::register(registrar);
        tank::register(registrar);
        page::register(registrar);
        crafting::register(registrar);
        saw::register(registrar);
        saw_window::register(registrar);
        powered_saw::register(registrar);
        #[cfg(feature = "jei")]
        viewer::register();
    }

    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        let tables = tables::tables();
        event.blocks.extend(tables.blocks.iter().map(|block| blocks::declare(tables, block)));
    }

    /// `onExtendPoiTypes`: lightning looks for the framed rod as it does for the copper one.
    fn extend_poi_types(&self, _: &RegistrationContext, event: &mut mod_api::ExtendPoiTypesEvent<'_>) {
        let Some(rod) = tables::tables().number("framedblocks:framed_lightning_rod").and_then(states::key) else { return };
        let Ok(states) = mod_api::StatePredicate::block(event.extensions.metadata(), rod, &[]) else { return };
        event.extensions.extend(mod_api::Identifier::parse("minecraft:lightning_rod").expect("a name"), states);
    }

    fn register_sprite_sources(&self, _: &RegistrationContext, event: &mut mod_api::RegisterSpriteSourcesEvent<'_>) {
        cuttings::know(event);
    }

    fn sprite_source_read(&self, _: &RegistrationContext, event: &mut mod_api::SpriteSourceReadEvent<'_>) {
        cuttings::make(event);
    }

    fn register_item_tint_sources(&self, _: &RegistrationContext, event: &mut RegisterItemTintSourcesEvent<'_>) {
        event.sources.push(pictures::SOURCE.into());
    }

    fn item_tint_source(&self, host: &dyn ClientHost, event: &mut ItemTintSourceEvent<'_>) {
        pictures::answer(host, event);
    }

    fn item_model_property(&self, _: &dyn ClientHost, event: &mut mod_api::ItemModelPropertyEvent<'_>) {
        if event.property == "framedblocks:blueprint_has_data" {
            event.value = blueprint::is_written(event.stack);
        }
    }

    fn component_types(&self, _: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.extend(COMPONENTS.map(|name| format!("{ID}:{name}")));
    }

    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.extend([ConfigKind::Client, ConfigKind::Server].map(|file| Config::new(ID, file, settings::text(file))));
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        page::loaded(host, event.config, true);
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        page::loaded(host, event.config, false);
    }

    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID {
            page::changed(host, event.key);
        }
    }

    fn standalone_models(&self, _: &RegistrationContext, event: &mut StandaloneModelsEvent<'_>) {
        settings::models_load();
        event.models.extend(draw::MODELS.into_iter().chain(draw::own::MODELS).map(Into::into));
        event.forms.extend(draw::own::forms());
    }

    fn add_section_geometry(&self, _: &RegistrationContext, event: &mut AddSectionGeometryEvent<'_>) {
        event.renderers.register(Arc::new(draw::Frames));
    }

    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        chest::clear();
        sign::clear();
        like::clear();
        overlays::forget(true);
        saw::forget(false);
        powered_saw::forget();
        page::world_closes();
    }

    /// Both halves of a double frame are heard: a mod can only change the one sound the game plays, so the other goes with it.
    fn play_level_sound_at_position(&self, host: HostSide, event: &mut PlayLevelSoundAtPositionEvent<'_>) -> Flow {
        like::play_also(host, Some(event.level), event.position, event.sound, *event.source, event.volume);
        Flow::Continue
    }

    fn play_level_sound_at_entity(&self, host: HostSide, event: &mut PlayLevelSoundAtEntityEvent<'_>) -> Flow {
        let at = match &host {
            HostSide::Client(host) => event.entity.position(*host),
            HostSide::Server(host) => event.entity.position(*host),
        };
        let level = match &host {
            HostSide::Client(_) => None,
            HostSide::Server(host) => event.entity.level(*host),
        };
        if let Some(at) = at {
            like::play_also(host, level, at, event.sound, *event.source, event.volume);
        }
        Flow::Continue
    }

    fn client_level_unload(&self, _: &mut dyn ClientHost, _: &mut ClientLevelUnloadEvent<'_>) {
        draw::store::clear();
        held::hide_all();
        insides::hide_all();
        chest::hide_all();
        sign::hide_all();
        draw::exact::clear();
        overlays::forget(false);
        saw::forget(true);
    }

    fn block_animate_tick(&self, host: &mut dyn ClientHost, event: &mut BlockAnimateTickEvent<'_>) {
        sparks::tick(host, event);
    }

    /// The hammer and the wrench do something to a block instead of digging it.
    fn left_click_block(&self, host: &mut dyn ServerHost, event: &mut LeftClickBlockEvent) -> Flow {
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if entity::left_click(host, player, event.pos) { Flow::Cancel } else { Flow::Continue }
    }

    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let host: &dyn Host = match &host {
            HostSide::Client(host) => &**host,
            HostSide::Server(host) => &**host,
        };
        entity::right_click(host, event);
        Flow::Continue
    }

    /// A player's own game says at once whether a click on a frame did something. The server does the rest.
    fn use_item_on_block(&self, host: HostSide, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        let HostSide::Client(host) = host else { return Flow::Continue };
        if event.click.side != LogicalSide::Client {
            return Flow::Continue;
        }
        let result = match event.phase {
            UsePhase::ItemBeforeBlock => roller::predict(host, event.click),
            UsePhase::Block => entity::predict(host, event.click)
                .or_else(|| acts::predict(host, event.click))
                .or_else(|| saw_window::predict(host, event.click))
                .or_else(|| chest::predict(host, event.click))
                .or_else(|| sign::predict(host, event.click))
                .or_else(|| tank::predict(host, event.click))
                .or_else(|| potted::predict(host, event.click))
                .or_else(|| insides::predict(host, event.click)),
            _ => None,
        };
        let Some(result) = result else { return Flow::Continue };
        if event.phase == UsePhase::Block
            && let Some(why) = entity::says_no(host, event.click, result)
        {
            let _ = host.show_action_bar(why);
        }
        *event.cancellation_result = result;
        event.cancelled = true;
        Flow::Cancel
    }

    fn loot_condition(&self, event: &mut LootConditionEvent<'_>) {
        loot::condition(event);
    }

    fn loot_function(&self, event: &mut LootFunctionEvent<'_>) {
        loot::function(event);
    }

    fn loot_drops(&self, host: &mut dyn ServerHost, event: &mut LootDropsEvent<'_>) {
        loot::blown_up(host, event);
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        loot::breaking(host, event);
        Flow::Continue
    }

    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        loot::drops(level, event);
        Flow::Continue
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        page::joined(host, event.player);
    }

    fn level_tick_post(&self, host: HostSide<'_>, event: &mut LevelTickPostEvent) {
        if let HostSide::Server(host) = host {
            // Also in every region that ticks by itself, where the end of the server's tick reaches nothing.
            let level = event.level;
            choose::on_server();
            like::sounds_age(level);
            acts::on_level(host, level);
            loot::all_broken();
            entity::on_level(host, level);
            roller::on_level(host, level);
            chest::on_level(host, level);
            sign::on_level(host, level);
            powered_saw::on_level(host, level);
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            fluid::know(host);
            page::on_server(host);
            crafting::on_server(host);
            loot::on_server(host);
            overlays::on_server(host);
            roller::on_server(host);
            sign::on_server(host);
            powered_saw::on_server(host);
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        page::show(host);
        choose::on_client(host);
        like::look_in_hand(host);
        fluid::on_client(host);
        overlays::on_client(host);
        roller::on_client(host);
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        choose::key(host, event);
    }

    fn mouse_scrolling(&self, host: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        choose::scroll(host, event)
    }

    fn register_gui_layers(&self, _: &RegistrationContext, event: &mut RegisterGuiLayersEvent<'_>) {
        event.layers.push(signs::layer());
        event.layers.push(choose::layer());
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        let size = event.draw.size().map(|v| v as i32);
        signs::draw(host, event.layer, event.draw);
        choose::draw(host, event.layer, event.draw, size[1]);
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _: &mut RenderFramePreEvent) {
        applicator_screen::frame(host);
        sign_screen::frame(host);
        saw_screen::frame(host);
        powered_screen::frame(host);
        ghost::begin(host);
        outline::begin();
    }

    fn submit_custom_geometry(&self, host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
        ghost::others(event.view.camera);
        ghost::draw(host, event.view.camera);
        ghost::half(host, event.view.camera);
    }

    fn render_level_stage(&self, host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        outline::draw(host, event.stage, event.draw);
    }

    fn block_highlight(&self, host: &dyn ClientHost, event: &mut BlockHighlightEvent) -> Flow {
        outline::highlight(host, event)
    }

    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        applicator_screen::tooltip(host, event);
        saw_screen::tooltip(host, event);
        long::item(host, event);
    }

    /// Another mod's window can lie over ours, such as the recipes of Just Enough Items.
    #[listener(priority = -100, receive_cancelled)]
    fn screen_render_pre(&self, host: &dyn ClientHost, event: &mut ScreenRenderPreEvent<'_>) -> Flow {
        self.covered.store(event.cancelled, Ordering::Relaxed);
        if !event.cancelled {
            roller::draw(host, event.draw);
        }
        Flow::Continue
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if self.covered.load(Ordering::Relaxed) {
            return;
        }
        applicator_screen::after(host, event);
        sign_screen::draw(host, event);
        saw_screen::after(host, event);
        powered_screen::after(host, event);
        roller::after(host, event);
    }

    fn screen_mouse_button_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        first([
            &|| applicator_screen::press(host, event.screen, event.button, event.modifiers),
            &|| saw_screen::press(host, event.screen, event.button, event.modifiers),
            &|| powered_screen::press(host, event.screen),
            &|| roller::press(host, event.screen.rect, event.screen.mouse, event.button),
            &|| sign_screen::press(host, event.screen, event.button),
        ])
    }

    fn screen_mouse_button_released_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
        first([&|| saw_screen::release(event.screen, event.button), &|| roller::release(host)])
    }

    fn screen_mouse_dragged_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
        first([&|| saw_screen::drag(host, event.screen, event.button), &|| roller::drag(host, event.screen.rect, event.screen.mouse)])
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        first([
            &|| saw_screen::wheel(event.screen, event.scroll[1]),
            &|| roller::wheel(host, event.screen.rect, event.screen.mouse, event.scroll[1]),
        ])
    }

    fn screen_key_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        first([
            &|| applicator_screen::key(event.screen, event.key),
            &|| saw_screen::key(host, event.screen, event.key, event.modifiers),
            &|| roller::key(host, event.key),
            &|| sign_screen::key(host, event.key, event.modifiers),
        ])
    }

    fn screen_char_typed_pre(&self, host: &dyn ClientHost, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        first([&|| saw_screen::typed(host, event.screen, event.c), &|| sign_screen::typed_char(host, event.c)])
    }

    /// The saw's window shows the server's recipes.
    fn datapack_sync(&self, _: &mut dyn ServerHost, event: &mut DatapackSyncEvent<'_>) {
        event.recipe_types.push(saw::RECIPES.into());
    }

    fn recipes_received(&self, _: &mut dyn ClientHost, _: &mut RecipesReceivedEvent) {
        saw::forget(true);
    }

    fn tags_updated(&self, host: HostSide, _: &mut TagsUpdatedEvent) {
        match &host {
            HostSide::Client(host) => {
                acts::know_trapdoors(*host);
                entity::know_tags(*host);
                like::know_sounds(*host);
            }
            HostSide::Server(host) => {
                acts::know_trapdoors(*host);
                entity::know_tags(*host);
                like::know_sounds(*host);
                saw::forget(false);
                crafting::forget();
            }
        }
        if let HostSide::Client(host) = host {
            draw::game::set_tagged(["framedblocks:non_occludeable", "minecraft:leaves"].map(|tag| entity::tagged(host, tag)));
        }
    }
}
