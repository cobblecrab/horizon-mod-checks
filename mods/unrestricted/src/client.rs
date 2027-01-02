//! What a player's game knows about the server it's on.
use std::sync::atomic::{AtomicBool, Ordering};

use crate::settings;

static ON_UNRESTRICTED_SERVER: AtomicBool = AtomicBool::new(false);
static EXTERNAL: AtomicBool = AtomicBool::new(false);

pub fn joined() {
    ON_UNRESTRICTED_SERVER.store(true, Ordering::Relaxed);
}

pub fn left() {
    ON_UNRESTRICTED_SERVER.store(false, Ordering::Relaxed);
}

/// Whether the server isn't the player's own world.
pub fn set_external(external: bool) {
    EXTERNAL.store(external, Ordering::Relaxed);
}

/// There the game doesn't sign what the player says.
pub fn on_unrestricted_server() -> bool {
    ON_UNRESTRICTED_SERVER.load(Ordering::Relaxed)
}

pub fn warns() -> bool {
    !on_unrestricted_server() && EXTERNAL.load(Ordering::Relaxed) && settings::client().warn
}

pub fn hides_toast() -> bool {
    on_unrestricted_server() && settings::client().hide_toast
}

pub fn hides_system_bar() -> bool {
    on_unrestricted_server() && settings::client().hide_system
}

pub fn hides_not_secure() -> bool {
    on_unrestricted_server() && settings::client().hide_insecure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Client, tests::alone};

    #[test]
    fn each_thing_is_hidden_only_there_and_only_when_its_setting_is_on() {
        let _alone = alone();
        let all = |on| Client { warn: on, hide_toast: on, hide_system: on, hide_insecure: on };
        let hidden = || [hides_toast(), hides_system_bar(), hides_not_secure()];
        set_external(true);
        for on in [true, false] {
            settings::set_client(all(on));
            joined();
            assert_eq!((hidden(), warns()), ([on; 3], false));
            left();
            assert_eq!((hidden(), warns()), ([false; 3], on));
        }
        settings::set_client(Client { hide_toast: false, ..all(true) });
        joined();
        assert_eq!(hidden(), [false, true, true]);
        settings::set_client(Client::DEFAULT);
        left();
        // The player's own world.
        set_external(false);
        assert!(!warns());
    }
}
