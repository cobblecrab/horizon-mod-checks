//! Explorer's Compass for Horizon: a compass that finds any structure you choose.
//!
//! A port of ChaosTheDude's Explorer's Compass (CC BY-NC-SA 4.0). `PORT.md` says where each thing it does is here.
use std::cell::Cell;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use mod_api::{
    BuildCreativeModeTabContentsEvent, ClientHost, ClientTickPostEvent, ComponentTypesEvent, Config, ConfigFile, ConfigKind,
    ConfigLoadingEvent, ConfigReloadingEvent, ContainerClickEvent, CreativeSlotEvent, EntityJoinLevelEvent, Flow, GuiLayer, GuiLayerDrawEvent,
    GuiLayerPlacement, Hand, Hooks, HostSide, HudMode, IPayloadContext, InteractionResult, ItemBarEvent, ItemModelRangePropertyEvent,
    ItemModelUpdateEvent, ItemPart, ItemStack, LevelTickPostEvent, LivingDeathEvent, PayloadId, PlayerRef, PlayerSwapHandsEvent,
    RegisterConfigsEvent, RegisterGuiLayersEvent, RegisterItemModelsEvent, RegisterRangeSelectItemModelPropertyEvent, Registrar,
    RegistrationContext, RenderFramePreEvent, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent,
    ServerAboutToStartEvent, ServerHost, ServerStartedEvent, ServerStoppingEvent, ServerTickEvent, ServerTickPhase, ShouldCauseReequipAnimationEvent,
    TagsUpdateCause, TagsUpdatedEvent, UseItemEvent,
};

use carried::Spot;
use config_file::Shared;
use server::{GoThere, News, SearchFor, SearchNext, Server};

#[macro_use]
mod say;
mod carried;
mod compass;
pub mod config_file;
mod hud;
mod java;
pub mod list;
pub mod names;
mod needle;
pub mod opened;
pub mod question;
mod screen;
pub mod search;
mod server;
mod settings;
pub mod spoken;
pub mod structures;

pub const ID: &str = "explorerscompass";
const ITEM: &str = "explorerscompass:explorerscompass";
const LAYER: &str = "explorerscompass:explorers_compass";
/// The number a compass picture goes by.
const ANGLE: &str = "explorerscompass:angle";
/// The part of the item's look that this mod answers, which works the angle out and shows the needle.
const POINTING: &str = "explorerscompass:pointing";

/// `ItemUtils.getHeldItem` in the player's own game.
fn compass_in_hand(host: &dyn ClientHost) -> Option<ItemStack> {
    let held = |hand| host.local_held_stack(hand).filter(|stack| stack.item().id(host) == ITEM);
    held(Hand::Main).or_else(|| held(Hand::Off))
}

thread_local! {
    /// The angle of the compass that is being drawn.
    static NOW: Cell<f32> = const { Cell::new(0.0) };
}

/// The compass itself (`ExplorersCompassItem`).
struct Compass(Arc<Server>, Arc<screen::Ui>);

#[mod_api::horizon_part]
impl ItemPart for Compass {
    fn use_item(&self, host: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let durability = settings::common().compass_durability;
        let broken = compass::is_broken(event.stack, durability);
        match host {
            HostSide::Client(host) => {
                let crouches = host.local_player().and_then(|player| player.entity().is_crouching(host));
                if crouches != Some(true) {
                    if broken {
                        return Some(InteractionResult::Pass);
                    }
                    self.1.open(host);
                } else {
                    self.1.empty(event.stack);
                }
            }
            HostSide::Server(host) => {
                let player = host.player(event.player)?;
                if player.entity().is_crouching(host) == Some(true) {
                    let slot = match event.hand {
                        Hand::Main => player.selected_slot(host)? as i32,
                        Hand::Off => carried::OFF_HAND,
                    };
                    self.0.stop(host, Spot::Slot { player: event.player, slot });
                } else if broken {
                    return Some(InteractionResult::Pass);
                } else {
                    told(self.0.tell(host, event.player));
                }
            }
        }
        Some(InteractionResult::Consume)
    }

    fn item_bar(&self, _: &dyn ClientHost, event: &mut ItemBarEvent<'_>) {
        *event.bar = compass::bar(compass::number(event.stack, &compass::DAMAGE), settings::common().compass_durability);
    }

    /// The hand doesn't go down and up while the compass counts, only when it has something new to say.
    fn should_cause_reequip_animation(&self, _: &dyn ClientHost, event: &mut ShouldCauseReequipAnimationEvent<'_>) {
        if event.old.and_then(compass::state) == compass::state(event.stack) {
            event.reequip = false;
        }
    }
}

/// Something the original fails at too, and only says in the log.
fn told(done: Result<(), String>) {
    if let Err(error) = done {
        say!("[{ID}] {error}");
    }
}

pub struct ExplorersCompass {
    server: Arc<Server>,
    ui: Arc<screen::Ui>,
    needle: Mutex<(needle::Needle, java::Random)>,
}

impl Default for ExplorersCompass {
    fn default() -> Self {
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as i64;
        Self { server: Arc::default(), ui: Arc::default(), needle: Mutex::new((needle::Needle::new(), java::Random::new(seed))) }
    }
}

const COMMON_FILE: &str = "explorerscompass-common.toml";
const CLIENT_FILE: &str = "explorerscompass-client.toml";

fn load_config(host: HostSide<'_>, config: &ConfigFile) {
    if config.mod_id != ID {
        return;
    }
    let name = match config.kind {
        ConfigKind::Common => COMMON_FILE,
        ConfigKind::Client => CLIENT_FILE,
        _ => return,
    };
    let checked = settings::load(config.kind, &config.text);
    let files = match host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    config_file::put_right(&Shared { mod_id: ID, files }, ID, name, &config.text, &checked);
}

/// What a player asked the server for.
fn asked(context: &mut dyn IPayloadContext, answer: impl FnOnce(&mut dyn ServerHost, PlayerRef) -> Result<(), String>) -> Result<(), String> {
    let player = context.player().map_err(|error| format!("{error:?}"))?;
    let host = context.server_host().map_err(|error| format!("{error:?}"))?;
    told(answer(host, player));
    Ok(())
}

#[mod_api::horizon_mod]
impl Hooks for ExplorersCompass {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let key = registrar.item_key(ITEM);
        let _ = self.server.compass.set(key);
        registrar.item_part(key, Compass(self.server.clone(), self.ui.clone()));

        let mut payloads = registrar.payload_handlers();
        let mut payloads = payloads.registrar("1");
        let id = |name: &str| PayloadId(format!("{ID}:{name}"));
        let server = self.server.clone();
        let to_search = payloads.play_to_server_typed(id("search"), move |wanted: SearchFor, context| {
            asked(context, |host, player| server.search(host, player, Some(wanted)))
        });
        let server = self.server.clone();
        let to_next = payloads.play_to_server_typed(id("continue_search"), move |_: SearchNext, context| {
            asked(context, |host, player| server.search(host, player, None))
        });
        let server = self.server.clone();
        let to_teleport = payloads.play_to_server_typed(id("teleport"), move |_: GoThere, context| {
            asked(context, |host, player| server.teleport(host, player))
        });
        let ui = self.ui.clone();
        let sync = payloads.play_to_client_typed(id("sync"), move |news: News, _| {
            ui.told(news);
            Ok(())
        });
        let _ = self.server.sync.set(sync);
        let _ = self.ui.search.set(to_search);
        let _ = self.ui.next.set(to_next);
        let _ = self.ui.teleport.set(to_teleport);
    }

    fn component_types(&self, _: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.extend(compass::ALL.map(str::to_owned));
    }

    fn register_configs(&self, _: HostSide<'_>, event: &mut RegisterConfigsEvent<'_>) {
        for kind in [ConfigKind::Common, ConfigKind::Client] {
            event.configs.push(Config::new(ID, kind, settings::default_text(kind)));
        }
    }

    fn config_loading(&self, host: HostSide<'_>, event: &mut ConfigLoadingEvent<'_>) {
        load_config(host, event.config);
    }

    fn config_reloading(&self, host: HostSide<'_>, event: &mut ConfigReloadingEvent<'_>) {
        load_config(host, event.config);
    }

    fn build_creative_mode_tab_contents(&self, _: &mut dyn ClientHost, event: &mut BuildCreativeModeTabContentsEvent<'_>) {
        if event.tab == "minecraft:tools_and_utilities"
            && let Some(&key) = self.server.compass.get()
        {
            event.items.push(ItemStack::of(key));
        }
    }

    fn server_about_to_start(&self, _: &mut dyn ServerHost, _: &mut ServerAboutToStartEvent) {
        self.server.forget();
    }

    fn tags_updated(&self, _: HostSide<'_>, event: &mut TagsUpdatedEvent) {
        if matches!(event.cause, TagsUpdateCause::ServerDataLoad { .. }) {
            self.server.tags_changed();
        }
    }

    fn server_started(&self, host: &mut dyn ServerHost, _: &mut ServerStartedEvent) {
        self.server.started(host);
    }

    fn server_stopping(&self, _: &mut dyn ServerHost, _: &mut ServerStoppingEvent) {
        self.server.forget();
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        match event.phase {
            ServerTickPhase::ServerTickStart { .. } => self.server.tick_begins(),
            ServerTickPhase::ServerTickEnd { .. } => self.server.tick_ends(host),
            _ => {}
        }
    }

    fn level_tick_post(&self, host: HostSide<'_>, _: &mut LevelTickPostEvent) {
        if let HostSide::Server(host) = host {
            self.server.look(host);
        }
    }

    fn container_click(&self, _: &mut dyn ServerHost, event: &mut ContainerClickEvent<'_>) -> Flow {
        self.server.clicked(event);
        Flow::Continue
    }

    fn creative_slot(&self, _: &mut dyn ServerHost, event: &mut CreativeSlotEvent<'_>) -> Flow {
        // As the player's own menu counts its slots.
        let slot = match event.slot {
            5..=8 => 108 - event.slot,
            9..=35 => event.slot,
            36..=44 => event.slot - 36,
            45 => carried::OFF_HAND,
            _ => return Flow::Continue,
        };
        self.server.replaced(event.player, slot);
        Flow::Continue
    }

    fn player_swap_hands(&self, host: &mut dyn ServerHost, event: &mut PlayerSwapHandsEvent<'_>) -> Flow {
        self.server.swapped_hands(host, event.player);
        Flow::Continue
    }

    /// Before the drops: when those are told, the slots are empty already.
    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        if event.kind == "minecraft:player"
            && let Some(player) = event.entity_ref(host)
        {
            self.server.died(host, player);
        }
        Flow::Continue
    }

    fn player_leaving(&self, _: &mut dyn ServerHost, event: &mut mod_api::PlayerLeavingEvent<'_>) {
        self.server.leaves(event.player);
    }

    fn entity_join_level(&self, host: &mut dyn ServerHost, event: &mut EntityJoinLevelEvent<'_>) -> Flow {
        if event.kind == "minecraft:item" {
            let host = &*host;
            self.server.joined(host, || host.item_entity(event.entity_ref(host)?));
        }
        Flow::Continue
    }

    // The player's own game.

    fn register_gui_layers(&self, _: &RegistrationContext, event: &mut RegisterGuiLayersEvent<'_>) {
        event.layers.push(GuiLayer { id: LAYER.into(), placement: GuiLayerPlacement::Above("minecraft:boss_overlay".into()) });
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        if event.layer != LAYER || host.hud_mode() != HudMode::AllVisible || host.debug_overlay_visible() || host.mod_screen().is_some() {
            return;
        }
        let beside = |screen: &str| settings::client().display_with_chat_open && matches!(screen, "chat" | "chat/in_bed");
        if host.current_screen().is_some_and(|screen| !beside(screen.id.as_str())) {
            return;
        }
        let Some(stack) = compass_in_hand(host).filter(|stack| !self.ui.is_emptied(stack)) else { return };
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

    /// `ExplorersCompassAngleState`. The number itself has no way to know who holds the compass, so it is worked out here.
    fn item_model_update(&self, _: &dyn ClientHost, event: &mut ItemModelUpdateEvent<'_>) {
        if event.kind != POINTING {
            return;
        }
        event.models.push("needle".into());
        let angle = event.owner.zip(event.level).map_or(0.0, |(owner, level)| {
            let target = if compass::state(event.stack) == Some(compass::FOUND) && !self.ui.is_emptied(event.stack) {
                let [x, z] = [compass::FOUND_X, compass::FOUND_Z].map(|which| compass::number(event.stack, &which));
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
            let mut both = self.needle.lock().unwrap_or_else(PoisonError::into_inner);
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
        self.ui.tick(host);
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _: &mut RenderFramePreEvent) {
        self.ui.frame(host);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        self.ui.draw(host, event);
    }

    fn screen_mouse_button_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        self.ui.press(host, event)
    }

    fn screen_mouse_button_released_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
        self.ui.release(host, event)
    }

    fn screen_mouse_dragged_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
        self.ui.drag(host, event)
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        self.ui.wheel(host, event)
    }

    fn screen_key_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        self.ui.key(host, event)
    }

    fn screen_char_typed_pre(&self, host: &dyn ClientHost, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        self.ui.typed(host, event)
    }
}

#[cfg(test)]
mod tests {
    use mod_api::__private::{ModPhase, PhaseOwner, contain_phase_refusals};
    use mod_api::testing::FakeHost;
    use mod_api::{ConfigFileError, ConfigPath};

    use super::*;

    /// A stack to write on. Which item it is doesn't matter to what the compass keeps.
    pub fn compass() -> ItemStack {
        use mod_api::prelude::*;
        let item = mod_api::Identifier::parse("minecraft:compass").unwrap();
        let mut host = FakeHost::new();
        // Only the first test of a thread has to.
        let _ = host.registries.resolve_items([item.clone()]);
        ItemStack::of(host.item_key(&item).unwrap())
    }

    /// Settings are read before there is a world, when little of the game can be asked.
    #[test]
    fn the_settings_are_read_while_the_game_starts() {
        let _alone = settings::tests::alone();
        let _phase = PhaseOwner::scope(ModPhase::Config);
        let read = |mod_id: &str, kind: ConfigKind, text: &str| {
            let config = ConfigFile::from(mod_api::__private::built::ConfigFile {
                mod_id: mod_id.to_owned(),
                kind,
                file: String::new(),
                text: text.to_owned(),
            });
            let refused = contain_phase_refusals(|| load_config(HostSide::Server(&mut StartingHost), &config));
            assert!(refused.is_ok(), "{refused:?}");
        };
        let ours = settings::COMMON_TEXT.replace("maxRadius = 10000", "maxRadius = 77");
        read(ID, ConfigKind::Common, &ours);
        read("another_mod", ConfigKind::Common, settings::COMMON_TEXT);
        assert_eq!(settings::common().max_radius, 77);
        read(ID, ConfigKind::Common, settings::COMMON_TEXT);
        assert_eq!(settings::common().max_radius, 10_000);
        read(ID, ConfigKind::Client, &settings::CLIENT_TEXT.replace("overlayLineOffset = 1", "overlayLineOffset = 4"));
        assert_eq!(settings::client().overlay_line_offset, 4);
        read(ID, ConfigKind::Client, settings::CLIENT_TEXT);
    }

    /// A right file is left alone, so nothing here is asked.
    struct NoFiles;
    impl mod_api::ConfigFiles for NoFiles {
        fn read(&self, _: &ConfigPath) -> Result<Vec<u8>, ConfigFileError> {
            unreachable!()
        }
        fn write(&self, _: &ConfigPath, _: &[u8]) -> Result<(), ConfigFileError> {
            unreachable!()
        }
        fn list(&self, _: &ConfigPath, _: Option<&str>, _: u32) -> Result<Vec<mod_api::ConfigEntry>, ConfigFileError> {
            unreachable!()
        }
        fn stat(&self, _: &ConfigPath) -> Result<Option<mod_api::ConfigStat>, ConfigFileError> {
            unreachable!()
        }
        fn delete(&self, _: &ConfigPath) -> Result<(), ConfigFileError> {
            unreachable!()
        }
    }

    /// Answers what may be asked while the settings load. Anything else goes to the game's check.
    struct StartingHost;
    impl mod_api::Host for StartingHost {}
    mod_api::impl_host_areas!(StartingHost, except(config));
    impl mod_api::prelude::ConfigHost for StartingHost {
        fn config_files(&self) -> &'static dyn mod_api::ConfigFiles {
            &NoFiles
        }
        fn setting(&self, _: &str, _: &str) -> Option<String> {
            None
        }
    }
    impl ServerHost for StartingHost {}
    mod_api::impl_server_host_areas!(StartingHost);

    /// Players need the mod too, and Horizon has to know that.
    #[test]
    fn players_need_the_mod() {
        let mods = [mod_api::ModEntry::new(ID, Box::new(ExplorersCompass::default()))];
        let needs = mod_api::testing::with_mods(mods.into(), || {
            assert_eq!(mod_api::__private::mods().len(), 1);
            mod_api::__private::client_requirement(ID)
        });
        assert!(needs.is_some(), "{needs:?}");
    }
}
