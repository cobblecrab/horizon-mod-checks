//! The controllers of one block, mob or item: `animatable/manager/AnimatableManager` of the original.
use crate::controller::AnimationController;
use crate::controller::PlayState;
use crate::raw_animation::RawAnimation;
use crate::render_state::{DataTicket, TicketData};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Default)]
pub struct Manager {
    controllers: Vec<AnimationController>,
    /// The controllers of `play`, with what each plays now.
    stateless: Vec<(String, Arc<Mutex<Option<RawAnimation>>>)>,
    data: TicketData,
    first_render_tick: f64,
}

impl Manager {
    /// Of two controllers with one name the last one counts, in the place of the first.
    pub fn new(controllers: Vec<AnimationController>) -> Self {
        let mut manager = Self::default();
        controllers.into_iter().for_each(|c| manager.add_controller(c));
        manager
    }
    pub fn controllers(&self) -> &[AnimationController] {
        &self.controllers
    }
    pub fn controller(&mut self, name: &str) -> Option<&mut AnimationController> {
        self.controllers.iter_mut().find(|c| c.name() == name)
    }
    pub fn add_controller(&mut self, controller: AnimationController) {
        self.stateless.retain(|(name, _)| name != controller.name());
        match self.controller(controller.name()) {
            Some(taken) => *taken = controller,
            None => self.controllers.push(controller),
        }
    }
    pub fn remove_controller(&mut self, name: &str) {
        self.controllers.retain(|c| c.name() != name);
        self.stateless.retain(|(n, _)| n != name);
    }
    pub fn set_data<T: Send + Sync + 'static>(&mut self, ticket: &DataTicket<T>, value: T) {
        self.data.set(ticket, value);
    }
    pub fn data<T: Send + Sync + 'static>(&self, ticket: &DataTicket<T>) -> Option<&T> {
        self.data.get(ticket)
    }

    /// Starts an animation by its name, on this controller or on the first one that knows it.
    pub fn trigger(&mut self, controller: Option<&str>, animation: &str, now: f64) {
        match controller {
            Some(name) => {
                if let Some(controller) = self.controller(name) {
                    controller.trigger_animation(animation, now);
                }
            }
            None => {
                self.controllers.iter_mut().any(|c| c.trigger_animation(animation, now));
            }
        }
    }
    /// Stops a triggered animation: this one, or whichever plays.
    pub fn stop_triggered(&mut self, controller: Option<&str>, animation: Option<&str>) {
        let stop = |c: &mut AnimationController| {
            animation.is_none_or(|name| c.is_triggered_animation(name)) && c.stop_triggered_animation()
        };
        match controller {
            Some(name) => {
                self.controller(name).map(stop);
            }
            None => {
                self.controllers.iter_mut().any(stop);
            }
        }
    }

    /// `StatelessAnimatable.playAnimation`: plays this on a controller that's only there for it.
    pub fn play(&mut self, animation: &RawAnimation) {
        let name = animation.key();
        if !self.stateless.iter().any(|(n, _)| *n == name) {
            if self.controller(&name).is_some() {
                return;
            }
            let now = Arc::new(Mutex::new(None));
            let plays = now.clone();
            self.add_controller(AnimationController::new(&name, 0, move |test| {
                let animation = plays.lock().unwrap_or_else(PoisonError::into_inner).clone();
                animation.map_or(PlayState::Stop, |animation| test.set_and_continue(&animation))
            }));
            self.stateless.push((name.clone(), now));
        }
        self.set_playing(&name, Some(animation.clone()));
    }
    pub fn stop_playing(&mut self, name: &str) {
        self.set_playing(name, None);
    }
    fn set_playing(&mut self, name: &str, animation: Option<RawAnimation>) {
        if let Some((_, now)) = self.stateless.iter().find(|(n, _)| n == name) {
            *now.lock().unwrap_or_else(PoisonError::into_inner) = animation;
        }
    }

    /// The original starts at 0 and only goes down from there, so in play it stays 0.
    pub(crate) fn mark_rendered_at(&mut self, tick: f64) {
        if self.first_render_tick > tick {
            self.first_render_tick = tick;
        }
    }
    pub fn first_render_tick(&self) -> f64 {
        self.first_render_tick
    }
    pub(crate) fn parts(&mut self) -> (&mut [AnimationController], &TicketData) {
        (&mut self.controllers, &self.data)
    }
}
