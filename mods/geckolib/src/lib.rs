//! GeckoLib for Horizon: moving 3D models for blocks, mobs, items and armour.
pub mod animation;
pub mod animation_file;
pub mod controller;
pub mod default_animations;
pub mod easing;
mod java_order;
#[cfg(test)]
mod beside_java;
pub mod armor;
pub mod block;
pub mod client;
pub mod entity;
pub mod faces;
pub mod geo_model;
pub mod layers;
pub mod in_view;
pub mod instances;
pub mod item;
pub mod json;
pub mod manager;
pub mod math;
pub mod model;
pub mod model_file;
pub mod network;
pub mod object;
pub mod point;
pub mod pose;
mod queries;
pub mod raw_animation;
pub mod render;
pub mod render_state;
pub mod render_type;
mod reload;
pub mod resources;
mod java;
mod said;
mod stack_ids;
pub mod shadow;
pub mod sounds;
pub mod subject;
pub mod timeline;

use mod_api::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Default)]
struct Mod {
    ticks: AtomicU32,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn component_types(&self, _: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.push(item::STACK_ID.to_owned());
    }
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        network::register(registrar);
    }
    fn level_load(&self, host: &mut dyn ServerHost, event: &mut LevelLoadEvent<'_>) {
        if event.dimension == "minecraft:overworld" {
            stack_ids::load(host);
        }
    }
    fn level_tick_post(&self, host: HostSide, event: &mut LevelTickPostEvent) {
        if let HostSide::Server(host) = host {
            stack_ids::save(host, event.level);
        }
    }
    fn should_cause_reequip_animation_in_slot(&self, _: &dyn ClientHost, event: &mut ShouldCauseReequipAnimationInSlotEvent<'_>) {
        if event.reequip && !event.slot_changed && event.old.is_some_and(|old| item::same_but_for_id(old, event.stack)) {
            event.reequip = false;
        }
    }
    fn render_frame_post(&self, _: &mut dyn ClientHost, event: &mut RenderFramePostEvent) {
        network::frame(event.world_partial_tick);
        in_view::next_frame();
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        // Nothing hurts when something gone is kept a little longer.
        if self.ticks.fetch_add(1, Ordering::Relaxed).is_multiple_of(200) {
            instances::sweep(host);
        }
    }
    fn register_special_model_renderer(&self, _: &RegistrationContext, event: &mut RegisterSpecialModelRendererEvent<'_>) {
        event.renderers.register_with_context("geckolib:geckolib".into(), SpecialModelContext::FRAME, Arc::new(item::Special));
    }
    fn register_entity_layers(&self, _: &RegistrationContext, event: &mut RegisterEntityLayersEvent<'_>) {
        armor::layers(event);
    }
    fn entity_outline(&self, host: &dyn ClientHost, event: &mut EntityOutlineEvent<'_>) {
        entity::outline(host, event);
    }
    fn add_client_reload_listeners(&self, _: &dyn ClientHost, event: &mut AddClientReloadListenersEvent<'_>) {
        if let Err(error) = reload::listen(event.listeners) {
            said::say!("Can't read GeckoLib's files: {error}");
        }
    }
}
