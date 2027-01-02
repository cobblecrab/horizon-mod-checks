//! Slow work in small pieces between the game's ticks (`WorldWorkerManager`).
use std::time::{Duration, Instant};

pub trait Work {
    fn has_work(&self) -> bool;
    /// One small piece. False when it is enough for this tick.
    fn do_work(&mut self) -> bool;
}

/// How long there is for it: what is left of a tick's 50 milliseconds, and 10 when that is less.
pub fn time_left(since_start: Duration) -> Duration {
    Duration::from_millis(50).saturating_sub(since_start).max(Duration::from_millis(10))
}

/// Does what there is time for, one after the other. What has nothing left to do is taken out and given to `done`.
pub fn take_turns<W: Work>(all: &mut Vec<W>, time: Duration, mut done: impl FnMut(W)) {
    let until = Instant::now() + time;
    let mut at = 0;
    while at < all.len() && Instant::now() < until {
        let again = all[at].do_work();
        if !all[at].has_work() {
            done(all.remove(at));
        } else if !again {
            at += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Count(u32, u32);

    impl Work for Count {
        fn has_work(&self) -> bool {
            self.0 < self.1
        }
        fn do_work(&mut self) -> bool {
            self.0 += 1;
            !self.0.is_multiple_of(10)
        }
    }

    #[test]
    fn each_gets_its_turn() {
        let mut all = vec![Count(0, 5), Count(0, 25), Count(0, 7)];
        let mut done = Vec::new();
        take_turns(&mut all, Duration::from_secs(9), |work| done.push(work.1));
        assert_eq!(done, [5, 7]);
        assert_eq!(all[0].0, 10, "it said that was enough");
        take_turns(&mut all, Duration::ZERO, |_| {});
        assert_eq!(all[0].0, 10, "no time");
    }

    #[test]
    fn a_slow_tick_still_leaves_some_time() {
        assert_eq!(time_left(Duration::from_millis(20)), Duration::from_millis(30));
        assert_eq!(time_left(Duration::from_millis(45)), Duration::from_millis(10));
        assert_eq!(time_left(Duration::from_millis(900)), Duration::from_millis(10));
    }
}
