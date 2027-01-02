//! Draws anything a mod wants, wherever it wants: `GeoObjectRenderer`.
use crate::faces::{FULL_BRIGHT, NO_OVERLAY};
use crate::instances::{Animatable, Instance, Sort};
use crate::render::{self, Kind, Renderer};
use crate::render_state::tickets;
use crate::client;
use mod_api::{BlockEntityDrawContext, ItemDisplayContext};
use std::sync::Arc;

pub struct Objects<R: Renderer> {
    name: String,
    renderer: R,
    animatable: Arc<Animatable>,
}

impl<R: Renderer> Objects<R> {
    /// `name` is any name that no item has.
    pub fn new(name: &str, renderer: R, animatable: Animatable) -> Self {
        Self { name: name.to_owned(), renderer, animatable: animatable.register(Sort::Singleton, name) }
    }
    /// Draws one of them where `draw` is now. `id` tells it from the others. Without `light` it's as bright as can be.
    pub fn draw(&self, id: i64, subject: &R::Of, light: Option<u32>, draw: &mut dyn BlockEntityDrawContext) {
        let mut state = client::state(draw);
        state.instance_id = id;
        state.set(&tickets::PACKED_LIGHT, light.unwrap_or(FULL_BRIGHT));
        state.set(&tickets::PACKED_OVERLAY, NO_OVERLAY);
        state.set(&tickets::IS_MOVING, false);
        self.animatable.with(&Instance::Singleton(self.name.clone(), id), ItemDisplayContext::None, |manager| {
            render::render(&self.renderer, subject, manager, state, Kind::Object, draw);
        });
    }
}
