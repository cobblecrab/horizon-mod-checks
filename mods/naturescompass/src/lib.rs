//! Nature's Compass for Horizon: a compass that points to any biome you choose. Using it opens a list of biomes, the search
//! runs on the server between ticks, and the needle, the lines on screen and the compass itself tell what came of it.
//!
//! A port of ChaosTheDude's Nature's Compass (CC BY-NC-SA 4.0). `PORT.md` lists what it does.
use mod_api::PayloadId;
use mod_api::{
    BuildCreativeModeTabContentsEvent, ClientHost, ClientTickPostEvent, ComponentTypesEvent, Config, ConfigFile, ConfigKind,
    ConfigLoadingEvent, ConfigReloadingEvent, ContainerClickEvent, CreativeSlotEvent, EntityJoinLevelEvent, Flow, GuiLayer,
    GuiLayerDrawEvent, GuiLayerPlacement, Hand, Hooks, HostSide, HudMode, InteractionResult, ItemBarEvent, ItemKey,
    ItemModelRangePropertyEvent, ItemModelUpdateEvent, ItemPart, ItemStack, LevelTickPostEvent, LivingDeathEvent, NodeDefault,
    PermissionGatherNodesEvent, PlayerSwapHandsEvent, RegisterConfigsEvent, RegisterGuiLayersEvent, RegisterItemModelsEvent,
    RegisterRangeSelectItemModelPropertyEvent, Registrar, RegistrationContext, RenderFramePreEvent, ScreenCharTypedPreEvent,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent,
    ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, ServerAboutToStartEvent, ServerHost, ServerStoppingEvent, ServerTickEvent,
    ServerTickPhase, ShouldCauseReequipAnimationEvent, TagsUpdatedEvent, ToClient, UseItemEvent,
};
use std::cell::Cell;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

#[macro_use]
mod say;
pub mod biomes;
pub mod carried;
pub mod config_file;
pub mod ground;
pub mod hud;
pub mod hunt;
pub mod java;
pub mod list;
pub mod needle;
pub mod opened;
pub mod parts;
pub mod screen;
pub mod search;
pub mod settings;
pub mod spoken;
pub mod teleport;
pub mod turns;

pub const ID: &str = "naturescompass";
pub const ITEM: &str = "naturescompass:naturescompass";
const LAYER: &str = "naturescompass:natures_compass";
/// The number a compass picture goes by.
const ANGLE: &str = "naturescompass:angle";
/// The part of the item's look that this mod answers, which works the angle out and shows the needle.
const POINTING: &str = "naturescompass:pointing";

/// `getHeldNatureCompass` in the player's own game.
pub fn compass_in_hand(host: &dyn ClientHost) -> Option<ItemStack> {
    let held = |hand| host.local_held_stack(hand).filter(|stack| stack.item().id(host) == ITEM);
    held(Hand::Main).or_else(|| held(Hand::Off))
}

thread_local! {
    /// The angle of the compass that is being drawn.
    static NOW: Cell<f32> = const { Cell::new(0.0) };
}

#[derive(Default)]
struct Shared {
    ui: screen::Ui,
    hunts: hunt::Hunts,
    news: OnceLock<ToClient<biomes::News>>,
    item: OnceLock<ItemKey>,
    needle: Mutex<(needle::Needle, java::Random)>,
    /// The compass this player just emptied by crouching, as it still looks until the server's empty one comes.
    emptied: Mutex<Option<ItemStack>>,
}

impl Shared {
    /// In Java the player's own game empties the compass too, at once. A mod can't change an item there, so it is taken
    /// for an empty one instead.
    fn is_emptied(&self, stack: &ItemStack) -> bool {
        self.emptied.lock().unwrap_or_else(PoisonError::into_inner).as_ref() == Some(stack)
    }
}

/// `NaturesCompassItem`.
struct Compass(Arc<Shared>);

#[mod_api::horizon_part]
impl ItemPart for Compass {
    fn use_item(&self, host: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let broken = parts::broken(event.stack, settings::common().compass_durability);
        match host {
            HostSide::Client(host) => {
                let player = host.local_player()?;
                if player.entity().is_crouching(host) == Some(true) {
                    *self.0.emptied.lock().unwrap_or_else(PoisonError::into_inner) = Some(event.stack.clone());
                    return Some(InteractionResult::Consume);
                }
                if broken {
                    return Some(InteractionResult::Pass);
                }
                self.0.ui.open(host);
            }
            HostSide::Server(host) => {
                let player = host.player(event.player)?;
                if player.entity().is_crouching(host) == Some(true) {
                    let slot = match event.hand {
                        Hand::Main => player.selected_slot(host)? as i32,
                        Hand::Off => carried::OFF_HAND,
                    };
                    self.0.hunts.empty(host, carried::Spot::Slot { player: event.player, slot });
                    return Some(InteractionResult::Consume);
                }
                if broken {
                    return Some(InteractionResult::Pass);
                }
                if let (Some(news), Some(to)) = (self.0.hunts.news(host, player), self.0.news.get())
                    && let Err(error) = to.send(host, player, &news)
                {
                    say!("[naturescompass] a player didn't get the list: {error:?}");
                }
            }
        }
        Some(InteractionResult::Consume)
    }

    fn item_bar(&self, _: &dyn ClientHost, event: &mut ItemBarEvent<'_>) {
        *event.bar = parts::bar(parts::number(event.stack, &parts::DAMAGE), settings::common().compass_durability);
    }

    /// `shouldCauseReequipAnimation`: the hand stays still while the compass only turns or counts.
    fn should_cause_reequip_animation(&self, host: &dyn ClientHost, event: &mut ShouldCauseReequipAnimationEvent<'_>) {
        let ours = |stack: &ItemStack| stack.item().id(host) == ITEM;
        if let Some(old) = event.old
            && ours(old)
            && ours(event.stack)
            && parts::state(old) == parts::state(event.stack)
        {
            event.reequip = false;
        }
    }
}

const COMMON_FILE: &str = "naturescompass-common.toml";
const CLIENT_FILE: &str = "naturescompass-client.toml";

fn load_config(host: HostSide, config: &ConfigFile) {
    let name = match config.kind {
        ConfigKind::Common => COMMON_FILE,
        ConfigKind::Client => CLIENT_FILE,
        _ => return,
    };
    if config.mod_id != ID {
        return;
    }
    let checked = settings::load(config.kind, &config.text);
    let files = match host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    config_file::put_right(&config_file::Shared { mod_id: ID, files }, ID, name, &config.text, &checked);
}

#[derive(Default)]
pub struct NaturesCompass(Arc<Shared>);

#[mod_api::horizon_mod]
impl Hooks for NaturesCompass {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let key = registrar.item_key(ITEM);
        registrar.item_part(key, Compass(self.0.clone()));
        let _ = self.0.item.set(key);
        let mut payloads = registrar.payload_handlers();
        let mut view = payloads.registrar(ID);
        let id = |path: &str| PayloadId(format!("{ID}:{path}"));
        let said = |error: &dyn std::fmt::Debug| format!("{error:?}");
        let shared = self.0.clone();
        let search = view.play_to_server_typed::<screen::SearchFor>(id("search"), move |ask, cx| {
            let player = cx.player().map_err(|e| said(&e))?;
            let start = ask.place();
            shared.hunts.search(cx.server_host().map_err(|e| said(&e))?, player, key, Some((ask.biome.0, start)));
            Ok(())
        });
        let shared = self.0.clone();
        let next = view.play_to_server_typed::<screen::SearchNext>(id("search_for_next"), move |_, cx| {
            let player = cx.player().map_err(|e| said(&e))?;
            shared.hunts.search(cx.server_host().map_err(|e| said(&e))?, player, key, None);
            Ok(())
        });
        let there = view.play_to_server_typed::<screen::GoThere>(id("teleport"), move |_, cx| {
            let player = cx.player().map_err(|e| said(&e))?;
            teleport::go(cx.server_host().map_err(|e| said(&e))?, player, key);
            Ok(())
        });
        let shared = self.0.clone();
        let news = view.play_to_client_typed::<biomes::News>(id("sync"), move |news, _| {
            shared.ui.told(news);
            Ok(())
        });
        let _ = self.0.ui.search.set(search);
        let _ = self.0.ui.next.set(next);
        let _ = self.0.ui.teleport.set(there);
        let _ = self.0.news.set(news);
    }

    fn component_types(&self, _: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.extend(parts::ALL.map(str::to_owned));
    }

    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        for (kind, text) in [(ConfigKind::Common, settings::COMMON_TEXT), (ConfigKind::Client, settings::CLIENT_TEXT)] {
            event.configs.push(Config::new(ID, kind, text));
        }
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        load_config(host, event.config);
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        load_config(host, event.config);
    }

    fn build_creative_mode_tab_contents(&self, _: &mut dyn ClientHost, event: &mut BuildCreativeModeTabContentsEvent<'_>) {
        if event.tab == "minecraft:tools_and_utilities"
            && let Some(key) = self.0.item.get()
        {
            event.items.push(ItemStack::of(*key));
        }
    }

    // The server.

    fn server_about_to_start(&self, _: &mut dyn ServerHost, _: &mut ServerAboutToStartEvent) {
        self.0.hunts.clear();
    }

    fn permission_gather_nodes(&self, event: &mut PermissionGatherNodesEvent<'_>) {
        if let Err(error) = event.nodes.add(teleport::permission(), NodeDefault::Nobody) {
            say!("[{ID}] no permission to teleport can be given: {error}");
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        match event.phase {
            ServerTickPhase::ServerTickStart { .. } => self.0.hunts.tick_starts(host),
            ServerTickPhase::ServerTickEnd { .. } => {
                if let Some(&key) = self.0.item.get() {
                    self.0.hunts.tick_ends(host, key);
                }
            }
            _ => {}
        }
    }

    /// With `[regions]` on a player is only here in their own part's turn.
    fn level_tick_post(&self, host: HostSide, _: &mut LevelTickPostEvent) {
        if let (HostSide::Server(host), Some(&key)) = (host, self.0.item.get()) {
            self.0.hunts.look(host, key);
        }
    }

    fn server_stopping(&self, _: &mut dyn ServerHost, _: &mut ServerStoppingEvent) {
        self.0.hunts.clear();
    }

    fn tags_updated(&self, _: HostSide, _: &mut TagsUpdatedEvent) {
        self.0.hunts.forget_tags();
    }

    fn container_click(&self, host: &mut dyn ServerHost, event: &mut ContainerClickEvent<'_>) -> Flow {
        self.0.hunts.clicked(host, event);
        Flow::Continue
    }

    fn creative_slot(&self, _: &mut dyn ServerHost, event: &mut CreativeSlotEvent<'_>) -> Flow {
        let Some(slot) = carried::own_slot(event.slot) else {
            return Flow::Continue;
        };
        self.0.hunts.replaced(event.player, slot);
        Flow::Continue
    }

    fn player_swap_hands(&self, host: &mut dyn ServerHost, event: &mut PlayerSwapHandsEvent<'_>) -> Flow {
        self.0.hunts.swapped_hands(host, event.player);
        Flow::Continue
    }

    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        if event.kind == "minecraft:player" {
            self.0.hunts.died(host, event.entity);
        }
        Flow::Continue
    }

    fn player_leaving(&self, _: &mut dyn ServerHost, event: &mut mod_api::PlayerLeavingEvent<'_>) {
        self.0.hunts.leaves(event.player);
    }

    fn entity_join_level(&self, host: &mut dyn ServerHost, event: &mut EntityJoinLevelEvent<'_>) -> Flow {
        if event.kind == "minecraft:item" {
            let host = &*host;
            self.0.hunts.joined(host, || host.item_entity(event.entity_ref(host)?));
        }
        Flow::Continue
    }

    // The player's own game.

    fn register_gui_layers(&self, _: &RegistrationContext, event: &mut RegisterGuiLayersEvent<'_>) {
        event.layers.push(GuiLayer { id: LAYER.into(), placement: GuiLayerPlacement::Above("minecraft:boss_overlay".into()) });
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        if event.layer != LAYER
            || host.hud_mode() != HudMode::AllVisible
            || host.debug_overlay_visible()
            || host.mod_screen().is_some()
        {
            return;
        }
        if let Some(screen) = host.current_screen()
            && !(settings::client().display_with_chat_open && matches!(screen.id.as_str(), "chat" | "chat/in_bed"))
        {
            return;
        }
        let Some(stack) = compass_in_hand(host).filter(|stack| !self.0.is_emptied(stack)) else {
            return;
        };
        let at = host.local_player().and_then(|player| player.entity().block_position(host)).unwrap_or_default();
        hud::draw(&mut *event.draw, &hud::lines(&screen::Mine(host), &stack, at));
    }

    fn register_item_models(&self, _: &RegistrationContext, event: &mut RegisterItemModelsEvent<'_>) {
        event.models.push(POINTING.into());
    }

    fn register_range_select_item_model_property(
        &self,
        _: &RegistrationContext,
        event: &mut RegisterRangeSelectItemModelPropertyEvent<'_>,
    ) {
        event.properties.push(ANGLE.into());
    }

    /// `NaturesCompassAngleState`. The number itself has no way to know who holds the compass, so it is worked out here.
    fn item_model_update(&self, _: &dyn ClientHost, event: &mut ItemModelUpdateEvent<'_>) {
        if event.kind != POINTING {
            return;
        }
        event.models.push("needle".into());
        let angle = event.owner.zip(event.level).map_or(0.0, |(owner, level)| {
            let target = if parts::state(event.stack) == Some(parts::FOUND) && !self.0.is_emptied(event.stack) {
                let [x, z] = [parts::FOUND_X, parts::FOUND_Z].map(|which| parts::number(event.stack, &which));
                Some([x, 0, z])
            } else {
                let here = level.respawn.as_ref().filter(|place| *place.dimension() == level.dimension);
                here.map(|place| [place.pos().x, place.pos().y, place.pos().z])
            };
            let holder = needle::Holder {
                at: owner.position,
                yaw: owner.visual_rotation_y_degrees,
                living: needle::lives(&owner.entity_type.to_string()),
                own: owner.is_local_player && level.runs_normally,
            };
            let mut both = self.0.needle.lock().unwrap_or_else(PoisonError::into_inner);
            let (needle, random) = &mut *both;
            needle.angle(holder, target, level.game_time, event.seed, || random.next_float())
        });
        NOW.set(angle);
    }

    fn item_model_range_property(&self, _: &dyn ClientHost, event: &mut ItemModelRangePropertyEvent<'_>) {
        if event.property == ANGLE {
            event.value = NOW.get();
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.0.ui.tick(host);
        // Once the server's own answer is there, nothing has to be hidden any more.
        let mut emptied = self.0.emptied.lock().unwrap_or_else(PoisonError::into_inner);
        if emptied.is_some() && ![Hand::Main, Hand::Off].iter().any(|hand| host.local_held_stack(*hand) == *emptied) {
            *emptied = None;
        }
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _: &mut RenderFramePreEvent) {
        self.0.ui.frame(host);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        self.0.ui.draw(host, event);
    }

    fn screen_mouse_button_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        self.0.ui.press(host, event)
    }

    fn screen_mouse_button_released_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
        self.0.ui.release(host, event)
    }

    fn screen_mouse_dragged_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
        self.0.ui.drag(host, event)
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        self.0.ui.wheel(host, event)
    }

    fn screen_key_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        self.0.ui.key(host, event)
    }

    fn screen_char_typed_pre(&self, host: &dyn ClientHost, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        self.0.ui.typed(host, event)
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
    fn the_settings_files_are_read_while_the_game_starts() {
        let _alone = settings::tests::alone();
        let read = |mod_id: &str, kind: ConfigKind, file: &str, text: String| {
            let config = ConfigFile::from(mod_api::__private::built::ConfigFile {
                mod_id: mod_id.to_owned(),
                kind,
                file: file.to_owned(),
                text,
            });
            let refused = contain_phase_refusals(|| load_config(HostSide::Server(&mut StartingHost), &config));
            assert!(refused.is_ok(), "{refused:?}");
        };
        let _phase = PhaseOwner::scope(ModPhase::Config);
        let more = settings::COMMON_TEXT.replace("maxNextSearches = 25", "maxNextSearches = 3");
        read("another_mod", ConfigKind::Common, COMMON_FILE, more.clone());
        assert_eq!(settings::common().max_next_searches, 25);
        read(ID, ConfigKind::Common, COMMON_FILE, more);
        assert_eq!(settings::common().max_next_searches, 3);
        read(ID, ConfigKind::Client, CLIENT_FILE, settings::CLIENT_TEXT.replace("overlayLineOffset = 1", "overlayLineOffset = 9"));
        assert_eq!(settings::client().overlay_line_offset, 9);
        for (kind, file) in [(ConfigKind::Common, COMMON_FILE), (ConfigKind::Client, CLIENT_FILE)] {
            read(ID, kind, file, settings::default_text(kind).to_owned());
        }
        assert_eq!((settings::common().max_next_searches, settings::client().overlay_line_offset), (25, 1));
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
