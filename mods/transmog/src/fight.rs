//! No looks for a while after a fight with another player: `TransmogUtils.startPvP`. Off unless someone sets it.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

/// When looks come back, in milliseconds since this first ran. 0: they aren't away.
static BACK: AtomicU64 = AtomicU64::new(0);
/// Whether there was a fight before. The original never forgets one, so only the first since the game started is new to it.
static BEFORE: AtomicBool = AtomicBool::new(false);
/// Whether the end of the pause still has to be told.
static TELL: AtomicBool = AtomicBool::new(false);

fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub fn paused() -> bool {
    let back = BACK.load(Ordering::Relaxed);
    back != 0 && now() < back
}

/// You hit a player, or one hit you.
pub fn start(seconds: i32) {
    let Ok(length @ 1..) = u64::try_from(seconds) else { return };
    if BEFORE.swap(true, Ordering::Relaxed) {
        say!("[transmog] Client player still involved in PvP, Extending transmog disable for another {seconds} seconds");
    } else {
        say!("[transmog] Client player involved in PvP, Disabling transmogs for {seconds} seconds");
    }
    BACK.store(now() + length * 1000, Ordering::Relaxed);
    TELL.store(true, Ordering::Relaxed);
}

pub fn tell_the_end() {
    if TELL.load(Ordering::Relaxed) && !paused() {
        TELL.store(false, Ordering::Relaxed);
        say!("[transmog] PvP Timer finished, Transmog re-enabled.");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn looks_are_away_only_for_the_time_that_was_set() {
        super::start(0);
        super::start(-3);
        assert!(!super::paused());
        super::start(1);
        assert!(super::paused());
        std::thread::sleep(std::time::Duration::from_millis(1050));
        assert!(!super::paused());
    }
}
