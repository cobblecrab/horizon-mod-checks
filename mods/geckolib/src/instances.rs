//! Which thing has which controllers: the `AnimatableInstanceCache`s of the original.
//!
//! In Java every mob and block entity carries its own; a mod in Horizon has no such object, so GeckoLib keeps them here, for as long
//! as the thing is there.
use crate::controller::AnimationController;
use crate::manager::Manager;
use crate::raw_animation::RawAnimation;
use mod_api::{BlockEntityRef, ClientHost, EntityRef, ItemDisplayContext};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

/// What a mod says of one kind of thing that moves: `GeoAnimatable`.
pub struct Animatable {
    /// `registerControllers`: made anew for every block, mob and item.
    controllers: Box<dyn Fn() -> Vec<AnimationController> + Send + Sync>,
    /// `isPerspectiveAware`: an item moves on its own in every place it's seen in.
    perspective_aware: bool,
}

/// The kinds of things that a name can stand for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sort {
    /// By the id of its block entity type.
    Block,
    /// By its entity type.
    Entity,
    /// A mob of another mod or the game, drawn by GeckoLib. By its entity type.
    Replaced,
    /// An item or armour. By a name the mod chooses.
    Singleton,
}

/// One thing that moves.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Instance {
    Block(BlockEntityRef),
    Entity(EntityRef),
    Replaced(EntityRef),
    /// Its name and `GeoItem.getId`.
    Singleton(String, i64),
}

/// What can be asked of controllers from outside the drawing.
#[derive(Clone, Debug)]
pub enum Act {
    Trigger { controller: Option<String>, animation: String, now: f64 },
    StopTriggered { controller: Option<String>, animation: Option<String> },
    /// `StatelessAnimatable`: a controller that exists only for this animation.
    Play(RawAnimation),
    StopPlaying(String),
}

struct Kept {
    /// One, or one for every place an item is seen in.
    managers: Vec<(Option<ItemDisplayContext>, Option<Manager>)>,
    /// What was asked while the thing was being drawn.
    waiting: Vec<Act>,
}

type ByName = HashMap<(Sort, String), Arc<Animatable>>;
static ANIMATABLES: LazyLock<Mutex<ByName>> = LazyLock::new(Mutex::default);
static KEPT: LazyLock<Mutex<HashMap<Instance, Kept>>> = LazyLock::new(Mutex::default);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Animatable {
    pub fn new(controllers: impl Fn() -> Vec<AnimationController> + Send + Sync + 'static) -> Self {
        Self { controllers: Box::new(controllers), perspective_aware: false }
    }
    pub fn perspective_aware(mut self) -> Self {
        self.perspective_aware = true;
        self
    }
    /// Makes it known, so that a message of the server finds it: `registerSyncedAnimatable`, and for blocks and mobs too.
    pub fn register(self, sort: Sort, name: &str) -> Arc<Self> {
        let known = Arc::new(self);
        known.register_as(sort, name);
        known
    }
    /// The same for one more name.
    pub fn register_as(self: &Arc<Self>, sort: Sort, name: &str) {
        lock(&ANIMATABLES).insert((sort, name.to_owned()), self.clone());
    }
    pub(crate) fn names(sort: Sort) -> Vec<String> {
        lock(&ANIMATABLES).keys().filter(|(of, _)| *of == sort).map(|(_, name)| name.clone()).collect()
    }
    pub fn find(sort: Sort, name: &str) -> Option<Arc<Self>> {
        lock(&ANIMATABLES).get(&(sort, name.to_owned())).cloned()
    }
    fn kept(&self) -> Kept {
        let places = if self.perspective_aware { ItemDisplayContext::ALL.map(Some).to_vec() } else { vec![None] };
        let managers = places.into_iter().map(|place| (place, Some(Manager::new((self.controllers)())))).collect();
        Kept { managers, waiting: Vec::new() }
    }

    /// `getManagerForId`: lends the controllers of this one thing. `place` only counts for items that move on their own per place.
    ///
    /// What is asked of them meanwhile, for example by a sound in the animation, is done right after.
    pub fn with<T>(&self, instance: &Instance, place: ItemDisplayContext, then: impl FnOnce(&mut Manager) -> T) -> T {
        let mut at = 0;
        let taken = {
            let mut all = lock(&KEPT);
            let kept = all.entry(instance.clone()).or_insert_with(|| self.kept());
            at = kept.managers.iter().position(|(p, _)| *p == Some(place)).unwrap_or(at);
            kept.managers[at].1.take()
        };
        // Already lent: the thing is drawn inside its own drawing. That gets controllers of its own.
        let own = taken.is_some();
        let mut manager = taken.unwrap_or_else(|| Manager::new((self.controllers)()));
        let out = then(&mut manager);
        if own && let Some(kept) = lock(&KEPT).get_mut(instance) {
            for act in std::mem::take(&mut kept.waiting) {
                act.on(&mut manager);
            }
            kept.managers[at].1 = Some(manager);
        }
        out
    }
    /// Asks something of the controllers of this one thing.
    pub fn act(&self, instance: &Instance, act: Act) {
        let mut all = lock(&KEPT);
        let kept = all.entry(instance.clone()).or_insert_with(|| self.kept());
        if kept.managers.iter().any(|(_, manager)| manager.is_none()) {
            kept.waiting.push(act);
            return;
        }
        kept.managers.iter_mut().flat_map(|(_, m)| m).for_each(|manager| act.on(manager));
    }
}

impl Act {
    fn on(&self, manager: &mut Manager) {
        match self {
            Self::Trigger { controller, animation, now } => manager.trigger(controller.as_deref(), animation, *now),
            Self::StopTriggered { controller, animation } => manager.stop_triggered(controller.as_deref(), animation.as_deref()),
            Self::Play(animation) => manager.play(animation),
            Self::StopPlaying(name) => manager.stop_playing(name),
        }
    }
}

/// Forgets the blocks and mobs that are gone. In Java that goes by itself, because the controllers are kept in the thing.
pub(crate) fn sweep(host: &dyn ClientHost) {
    lock(&KEPT).retain(|instance, _| match instance {
        Instance::Block(block) => block.position(host).is_some(),
        Instance::Entity(entity) | Instance::Replaced(entity) => entity.position(host).is_some(),
        Instance::Singleton(..) => true,
    });
}
