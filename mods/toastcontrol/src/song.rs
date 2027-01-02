//! The song that plays keeps Horizon's own pop-up, but comes after all others, as in Java.
use std::cell::Cell;

thread_local! {
    /// Asked for in this frame, and whether it's hidden.
    static ASKED: Cell<Option<bool>> = const { Cell::new(None) };
    static NOW: Cell<bool> = const { Cell::new(false) };
}

/// Whether the game's own may go on. If not, it comes at the end of the frame.
pub fn later(hidden: bool) -> bool {
    if NOW.get() {
        return true;
    }
    ASKED.set(Some(hidden));
    false
}

pub fn due() -> Option<bool> {
    let hidden = ASKED.take()?;
    NOW.set(true);
    Some(hidden)
}

pub fn done() {
    NOW.set(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_song_waits_for_the_end_of_the_frame() {
        assert_eq!(due(), None);
        assert!(!later(true));
        assert_eq!(due(), Some(true));
        assert!(later(true));
        done();
        assert_eq!(due(), None);
        assert!(!later(false));
    }
}
