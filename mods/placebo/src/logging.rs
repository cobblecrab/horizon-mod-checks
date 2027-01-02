//! Lines for the game's log. What a mod writes with `log::error!` and its like goes nowhere in Horizon: the game has a `log` of its
//! own, and the mods share another. This hands the lines over, for every mod of ours that's there.
use std::sync::{Mutex, OnceLock, PoisonError};

use log::{Level, LevelFilter, Log, Metadata, Record};

/// Writes a line: how bad it is, from 1 for an error to 3 for something to know, whose it is, and what it says.
type Sink = fn(u8, &str, &str);

static SINK: OnceLock<Sink> = OnceLock::new();
/// Lines from before the game can take them.
static WAITING: Mutex<Vec<(u8, String, String)>> = Mutex::new(Vec::new());

struct Forward;

/// `mod_placebo::registry` belongs to `placebo`.
fn owner(target: &str) -> &str {
    let first = target.split("::").next().unwrap_or(target);
    first.strip_prefix("mod_").unwrap_or(first)
}

impl Log for Forward {
    fn enabled(&self, about: &Metadata<'_>) -> bool {
        about.level() <= Level::Info
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let (level, owner, text) = (record.level() as u8, owner(record.target()), record.args().to_string());
        let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        match SINK.get() {
            Some(sink) => sink(level, owner, &text),
            // Nobody reads more than this.
            None if waiting.len() < 1000 => waiting.push((level, owner.to_owned(), text)),
            None => {}
        }
    }

    fn flush(&self) {}
}

pub(crate) fn start() {
    // Somebody else may have done it already.
    if log::set_logger(&Forward).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
}

/// From `src/game/data.rs`, when a world opens.
pub fn connect(sink: Sink) {
    let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    if SINK.set(sink).is_ok() {
        for (level, owner, text) in waiting.drain(..) {
            sink(level, &owner, &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::owner;

    #[test]
    fn a_line_belongs_to_a_mod() {
        assert_eq!(owner("mod_placebo::registry"), "placebo");
        assert_eq!(owner("other"), "other");
    }
}
