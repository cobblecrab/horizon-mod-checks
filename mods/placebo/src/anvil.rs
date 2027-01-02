//! `AnvilLandEvent`: an anvil that fell is a block again.
use std::{
    cell::RefCell,
    sync::{Arc, PoisonError, RwLock},
};

use mod_api::{BlockMetadata, HostBlockStates, LevelRef, ServerHost};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    /// `minecraft:overworld`
    pub dimension: String,
    pub position: [i32; 3],
    /// `minecraft:anvil`
    pub block: String,
}

type Listener = Arc<dyn Fn(&mut dyn ServerHost, &Landed) + Send + Sync>;

static LISTENERS: RwLock<Vec<Listener>> = RwLock::new(Vec::new());

thread_local! {
    /// Between an anvil's landing and the end of its level's tick, which is the same thread. With regions on, each region has its own
    /// thread, and nobody else can look at its land.
    static WAITING: RefCell<Vec<Landed>> = const { RefCell::new(Vec::new()) };
}

/// Told at the end of its level's tick, in the region where it landed.
pub fn on_land(listener: impl Fn(&mut dyn ServerHost, &Landed) + Send + Sync + 'static) {
    LISTENERS.write().unwrap_or_else(PoisonError::into_inner).push(Arc::new(listener));
}

/// From `src/mixins/anvil.rs`: an anvil comes down here, where none stands yet. It may still break.
pub fn landing(dimension: &str, position: [i32; 3], block: &str) {
    if !LISTENERS.read().unwrap_or_else(PoisonError::into_inner).is_empty() {
        WAITING.with_borrow_mut(|waiting| waiting.push(Landed { dimension: dimension.to_owned(), position, block: block.to_owned() }));
    }
}

/// `level` has ticked.
pub(crate) fn tell(host: &mut dyn ServerHost, level: LevelRef) {
    let mut waiting = WAITING.take();
    // Another level's are only left over when the game broke off its tick.
    waiting.retain(|landed| landed.dimension == level.dimension_id());
    if waiting.is_empty() {
        return;
    }
    let listeners = LISTENERS.read().unwrap_or_else(PoisonError::into_inner).clone();
    for landed in &waiting {
        let there = level.block_state(host, landed.position);
        if there.is_none_or(|there| !host.block_states().name(there.block()).is_ok_and(|name| *name == *landed.block)) {
            continue;
        }
        listeners.iter().for_each(|listener| listener(host, landed));
    }
}
