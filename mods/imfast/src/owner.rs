// The player whose own single-player world it is. See `lend` in src/lib.rs.
use super::Hub;
use horizon_client::lan::guest::Guest;

fn with_owner(hub: &mut Hub, change: impl FnOnce(&mut Guest)) {
    if let Some(owner) = hub.singleplayer_owner {
        hub.guests.update_by_uuid(owner, |_| true, change);
    }
}

pub fn lend(hub: &mut Hub) {
    with_owner(hub, |guest| {
        if let Some(motion) = guest.motion.as_mut() {
            let impulse = &mut motion.impulse;
            impulse.reset_grace_time =
                ::mod_imfast::lend(impulse.reset_grace_time);
        }
    });
}

pub fn give_back(hub: &mut Hub) {
    with_owner(hub, |guest| {
        if let Some(motion) = guest.motion.as_mut() {
            let impulse = &mut motion.impulse;
            impulse.reset_grace_time =
                ::mod_imfast::give_back(impulse.reset_grace_time);
        }
    });
}
