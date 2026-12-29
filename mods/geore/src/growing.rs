//! Which geodes grow in new ground. As in the original, a world goes by what the switches said when it was opened.
use std::sync::{Mutex, PoisonError};

use serde_json::json;

use crate::ID;
use crate::ores::{PLACES, SWITCHES};
use crate::settings;

/// The biome modifiers of the open world. Nothing while none is open.
static OPEN: Mutex<Option<Vec<[String; 3]>>> = Mutex::new(None);

/// Whether budding blocks can be picked up in the open world. Nothing while none is open.
static MOVABLE: Mutex<Option<bool>> = Mutex::new(None);

/// Whether budding blocks can be picked up in the world being opened, or in the one that is open. The original looks at the
/// switch once for each world, so a change while playing counts from the next time, also after `/reload`.
pub fn movable() -> bool {
    let open = *MOVABLE.lock().unwrap_or_else(PoisonError::into_inner);
    open.unwrap_or_else(|| settings::is_on(settings::MOVABLE))
}

/// The biome modifiers whose switch is on now: the mod, the file's name and what it says.
fn switched_on() -> Vec<[String; 3]> {
    let is_on = |ore: &str| {
        let switch = SWITCHES.iter().position(|(other, ..)| *other == ore);
        switch.is_some_and(|switch| settings::is_on(settings::switch(switch)))
    };
    PLACES
        .iter()
        .filter(|(_, ore, ..)| is_on(ore))
        .map(|(name, _, biomes, feature)| {
            let modifier = json!({
                "type": "neoforge:add_features",
                "biomes": biomes,
                "features": feature,
                "step": "local_modifications",
            });
            let file = format!("data/{ID}/neoforge/biome_modifier/{name}.json");
            [ID.to_owned(), file, modifier.to_string()]
        })
        .collect()
}

/// The biome modifiers that count for the world being opened, or for the one that is open.
pub fn modifiers() -> Vec<[String; 3]> {
    let open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    open.clone().unwrap_or_else(switched_on)
}

/// A world opened: its geodes and what can be picked up stay as they are now.
pub fn keep() {
    *OPEN.lock().unwrap_or_else(PoisonError::into_inner) = Some(switched_on());
    *MOVABLE.lock().unwrap_or_else(PoisonError::into_inner) = Some(settings::is_on(settings::MOVABLE));
}
/// The world closed.
pub fn let_go() {
    *OPEN.lock().unwrap_or_else(PoisonError::into_inner) = None;
    *MOVABLE.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_goes_by_the_switches_as_they_were_when_it_opened() {
        let _alone = settings::tests::alone();
        let coal = settings::switch(SWITCHES.iter().position(|(ore, ..)| *ore == "coal").unwrap());
        let grows = || modifiers().iter().any(|[_, file, _]| file.ends_with("/coal_geode.json"));
        let before = settings::number(coal);
        settings::set(coal, 1.0);
        assert!(grows());
        keep();
        settings::set(coal, 0.0);
        assert!(grows());
        let_go();
        assert!(!grows());
        keep();
        settings::set(coal, 1.0);
        assert!(!grows());
        let_go();
        settings::set(coal, before);
    }

    #[test]
    fn a_world_goes_by_the_switch_for_moving_as_it_was_when_it_opened() {
        let _alone = settings::tests::alone();
        let before = settings::number(settings::MOVABLE);
        let_go();
        settings::set(settings::MOVABLE, 0.0);
        keep();
        settings::set(settings::MOVABLE, 1.0);
        assert!(!movable());
        let_go();
        assert!(movable());
        let_go();
        settings::set(settings::MOVABLE, before);
    }
}
