//! GuideME: guide books in the game, with 3D scenes.
#[macro_use]
mod say;

pub mod api;
pub mod client;
pub mod color;
pub mod commands;
pub mod config_file;
pub mod config_page;
pub mod dialog;
pub mod engine;
pub mod guides;
pub mod item;
pub mod layout;
pub mod lenient;
pub mod md;
pub mod network;
pub mod page;
pub mod scene;
pub mod search;
pub mod settings;
pub mod spoken;
pub mod structures;
pub mod style;
pub mod writers;
pub mod written;

use client::recipes::{Book, SENT};
use client::ui::Ui;
use mod_api::{
    ClientHost, ClientPlayerLoggingOutEvent, ClientResourcesReloadedEvent, ClientSetupEvent,
    ClientTickPostEvent, CommandEvent, Component, ComponentTypesEvent, Config, ConfigFile,
    ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, DatapackSyncEvent, Flow, Hooks, HostSide,
    ItemKey, ItemModelUpdateEvent, ItemTooltipEvent, RecipesReceivedEvent,
    RegisterClientCommandsEvent, RegisterCommandsEvent, RegisterConfigsEvent,
    RegisterItemModelsEvent, Registrar, RegistrationContext, RenderFramePreEvent,
    RunModCommandEvent, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, ServerHost,
    ServerTickEvent, SettingChangedEvent, ToClient,
};
use structures::Structures;

use std::sync::{Arc, OnceLock};

pub const ID: &str = "guideme";

fn load_config(host: HostSide, config: &ConfigFile) {
    if config.mod_id != ID || config.kind != ConfigKind::Client {
        return;
    }
    let checked = settings::load(&config.text);
    config_page::settings_changed();
    let files = match host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    let folder = config_file::Shared { mod_id: ID, files };
    config_file::put_right(&folder, ID, settings::FILE, &config.text, &checked);
}

#[derive(Default)]
pub struct GuideMe {
    ui: Arc<Ui>,
    item: OnceLock<ItemKey>,
    to_players: OnceLock<ToClient<network::OpenGuide>>,
    structures: Structures,
}

#[mod_api::horizon_mod]
impl Hooks for GuideMe {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let key = registrar.item_key(item::ITEM);
        registrar.item_part(key, item::GuideItem(self.ui.clone()));
        let _ = self.item.set(key);
        let _ = self
            .to_players
            .set(network::register(registrar, self.ui.clone()));
        commands::register(registrar, &self.ui);
        client::hotkey::register(registrar);
        config_page::register(registrar);
    }

    fn component_types(&self, _: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.push(item::GUIDE_ID.id().to_owned());
    }

    fn register_item_models(
        &self,
        _: &RegistrationContext,
        event: &mut RegisterItemModelsEvent<'_>,
    ) {
        event.models.push(item::LOOK.into());
    }

    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event
            .commands
            .extend(commands::on_the_server(self.structures.here()));
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let (Some(item), Some(to_players)) = (self.item.get(), self.to_players.get()) else {
            return Flow::Continue;
        };
        commands::run(host, event.command, *item, to_players, &self.structures)
    }

    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        event.commands.extend(commands::on_the_client());
    }

    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        let invocation = host
            .client_session()
            .client_command_invocation(event.command);
        invocation.map_or(Flow::Continue, |invocation| {
            commands::run_here(host, &invocation, &self.ui)
        })
    }

    /// `GuideItemDispatchModel`: the look that the guide wants, or the usual one.
    fn item_model_update(&self, _: &dyn ClientHost, event: &mut ItemModelUpdateEvent<'_>) {
        if event.kind == item::LOOK {
            event.models.push(item::look(&self.ui, event.stack));
        }
    }

    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        let config = Config::new(ID, ConfigKind::Client, settings::TEXT);
        event.configs.push(config.file(settings::FILE));
    }

    fn config_loading(&self, host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        load_config(host, event.config);
    }

    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID {
            config_page::changed(host, event.key);
        }
    }

    fn config_reloading(&self, host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        load_config(host, event.config);
    }

    /// `PlatformEvents`: recipes that a player's own game needs to show them.
    fn datapack_sync(&self, _: &mut dyn ServerHost, event: &mut DatapackSyncEvent<'_>) {
        for (kind, _) in SENT {
            if !event.recipe_types.iter().any(|there| there == kind) {
                event.recipe_types.push(kind.to_owned());
            }
        }
    }

    // The player's own game.

    fn client_setup(&self, host: &mut dyn ClientHost, _: &mut ClientSetupEvent) {
        self.structures.is_here();
        self.ui.read(host);
    }

    fn client_resources_reloaded(
        &self,
        _: &mut dyn ClientHost,
        _: &mut ClientResourcesReloadedEvent,
    ) {
        self.ui.stale();
    }

    fn recipes_received(&self, host: &mut dyn ClientHost, _: &mut RecipesReceivedEvent) {
        self.ui.recipes(Book::read(host));
    }

    fn client_player_logging_out(
        &self,
        _: &mut dyn ClientHost,
        _: &mut ClientPlayerLoggingOutEvent,
    ) {
        self.ui.left();
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.ui.tick(host);
        if host.local_player().is_none() {
            // Without a world the game doesn't tell of its frames.
            self.ui.frame(host);
        }
        self.structures.tick(host, &self.ui);
        config_page::show(host);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, _: &mut ServerTickEvent<'_>) {
        let any = || Some(item::of(*self.item.get()?, item::ITEM));
        self.structures.serve(host, any);
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _: &mut RenderFramePreEvent) {
        if let Some(guide) = api::take_asked() {
            self.ui.open_by_name(host, &guide, None);
        }
        self.ui.frame(host);
    }

    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        self.ui.tooltip(host, event);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        self.ui.draw(host, event);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        self.ui.press(host, event)
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        self.ui.release(host, event)
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        self.ui.drag(host, event)
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        self.ui.wheel(host, event)
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        self.ui.key(host, event)
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        self.ui.typed(host, event)
    }
}
