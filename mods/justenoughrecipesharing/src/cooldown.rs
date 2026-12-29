//! How long a player waits before sharing again (`ShareRecipePacket.isOnCooldown`).
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// `SHARE_COOLDOWN_MILLIS`.
const WAIT: i64 = 3_000;

/// When each player last shared, by the clock of the computer. As in the original it isn't kept with a world.
#[derive(Default)]
pub struct Cooldown(Mutex<HashMap<u128, i64>>);

impl Cooldown {
    /// A player wants to share at this moment. When it is too early, how many seconds are left.
    pub fn ask(&self, player: u128, now: i64) -> Option<i64> {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        last.retain(|_, shared| now - *shared < WAIT);
        if let Some(shared) = last.get(&player) {
            return Some((WAIT - (now - shared) + 999) / 1_000);
        }
        last.insert(player, now);
        None
    }
}

/// `System.currentTimeMillis`.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_waits_three_seconds_and_hears_how_long() {
        let wait = Cooldown::default();
        assert_eq!(wait.ask(1, 10_000), None);
        for (now, left) in [(10_000, 3), (10_001, 3), (11_000, 2), (11_999, 2), (12_000, 1), (12_999, 1)] {
            assert_eq!(wait.ask(1, now), Some(left), "{now}");
        }
        assert_eq!(wait.ask(2, 12_999), None, "everyone waits for themselves");
        assert_eq!(wait.ask(1, 13_000), None, "asking too early doesn't make it longer");
        assert_eq!(wait.ask(1, 13_001), Some(3));
    }
}
