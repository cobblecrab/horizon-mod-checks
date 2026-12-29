//! imfast for Horizon: the server doesn't pull back a player, or what they ride, for moving very fast.
//!
//! The original changes five numbers in Java's `ServerGamePacketListenerImpl`. `horizon-mod.toml` says where each one is in Horizon.
use mod_api::{self, Flow, Hooks, LoopContext, MoveFail, PlayerMoveCheckEvent};

#[derive(Default)]
struct Mod;

/// Whether the original lets this move stand. It raises the distance of "moved wrongly" until nothing reaches it, and leaves alone
/// the check that keeps a player out of a block. The speed limit is off before the game gets to it (`no_speed_limit`).
fn stands(reason: MoveFail) -> bool {
    matches!(reason, MoveFail::Wrongly)
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn player_move_check(&self, _: &dyn LoopContext, event: &mut PlayerMoveCheckEvent<'_>) -> Flow {
        if stands(event.reason) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

/// No push gives this many ticks, so it says that they are lent.
const LENT: i32 = i32::MAX;

/// The single-player owner's ticks without "moved wrongly" while their packets are read.
pub fn lend(ticks: i32) -> i32 {
    if ticks == 0 { LENT } else { ticks }
}

/// Undoes [`lend`].
pub fn give_back(ticks: i32) -> i32 {
    if ticks == LENT { 0 } else { ticks }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOD_ID: &str = "imfast";

    #[test]
    fn only_moved_wrongly_stands() {
        assert!(stands(MoveFail::Wrongly));
        assert!(!stands(MoveFail::TooQuickly));
        assert!(!stands(MoveFail::ClippedIntoBlock));
    }

    #[test]
    fn what_is_lent_is_given_back() {
        assert!(lend(0) > 0);
        assert_eq!(give_back(lend(0)), 0);
        assert_eq!(give_back(0), 0);
    }

    #[test]
    fn a_pushs_own_ticks_stay_as_they_are() {
        for ticks in [1, 2, 40] {
            assert_eq!(lend(ticks), ticks);
            assert_eq!(give_back(ticks), ticks);
        }
    }

    /// Horizon refuses a mod for the server alone that needs something on the client.
    #[test]
    fn players_do_not_need_the_mod() {
        let mods = [mod_api::ModEntry::new(MOD_ID, Box::new(Mod))];
        let needs = mod_api::testing::with_mods(mods.into(), || {
            assert_eq!(mod_api::__private::mods().len(), 1);
            mod_api::__private::client_requirement(MOD_ID)
        });
        assert_eq!(needs, None);
    }
}
