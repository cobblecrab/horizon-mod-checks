//! What the narrator is told about an open guide. Horizon's narrator reads the game's own screens as Java does, but knows
//! nothing of what a mod draws itself. The mixins `src/mixins/narrated.rs` and `narrating.rs` hand it this. Beside that: which
//! website a guide asks to open, for `linked.rs` and `link_drawn.rs`.
use std::cell::{Cell, RefCell};

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Can be reached, but says nothing: the list of pages and the bar at the right.
    Quiet,
    Button,
    /// With what is typed in it.
    Box(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub what: What,
    pub name: String,
    /// In dots of the interface.
    pub rect: [f32; 4],
    /// In the order Tab goes through them.
    pub order: i32,
    pub hovered: bool,
    pub focused: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spoken {
    pub title: &'static str,
    /// Only what can be used: the narrator passes over the rest.
    pub parts: Vec<Said>,
}

thread_local! {
    static WANTED: Cell<bool> = const { Cell::new(false) };
    static LAST: RefCell<Option<Spoken>> = const { RefCell::new(None) };
    static KEYBOARD: Cell<bool> = const { Cell::new(false) };
    static LINK: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The game asks about [`LINK`] at this moment.
    static ASKING: Cell<bool> = const { Cell::new(false) };
}

/// `getLastInputType().isKeyboard()`, from the mixin just before a frame is drawn.
pub fn keyboard_used_last(keyboard: bool) {
    KEYBOARD.set(keyboard);
}

pub fn was_keyboard() -> bool {
    KEYBOARD.get()
}

/// The frame's screen, for the mixin. `narrating` is whether the narrator wants the next one.
pub fn take(narrating: bool) -> Option<Spoken> {
    WANTED.set(narrating);
    LAST.take()
}

/// The screen was drawn.
pub fn say(spoken: impl FnOnce() -> Spoken) {
    if WANTED.get() {
        LAST.set(Some(spoken()));
    }
}

/// The website of the link that was clicked in the open guide.
pub fn link(address: Option<String>) {
    LINK.set(address);
}

pub fn is_ours(address: &str) -> bool {
    LINK.with_borrow(|link| link.as_deref() == Some(address))
}

/// The game asks about this address now, or about none. Whether it is the guide's own link.
pub fn asking(address: Option<&str>) -> bool {
    let ours = address.is_some_and(is_ours);
    ASKING.set(ours);
    ours
}

/// The question about a link stands in the place of the guide.
pub fn is_asking() -> bool {
    ASKING.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_made_when_nobody_listens() {
        take(false);
        say(|| panic!("the narrator is off"));
        assert_eq!(take(true), None);
        say(Spoken::default);
        assert_eq!(take(true), Some(Spoken::default()));
    }

    #[test]
    fn only_our_own_link_is_ours() {
        link(Some("https://a.example/".to_owned()));
        assert!(is_ours("https://a.example/") && !is_ours("https://b.example/"));
        link(None);
        assert!(!is_ours("https://a.example/"));
    }
}
