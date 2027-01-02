//! What the narrator is told about the list screen. Horizon's narrator reads the game's own screens as Java does, and a
//! mod's text box, but knows nothing of what a mod draws itself. The mixins in `src/mixins/narrated.rs` and `narrating.rs`
//! hand it this.
use crate::list::{Part, Rect, Screen};
use std::cell::{Cell, RefCell};

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Button,
    /// The game reads the box itself. This only says which one it is.
    Box,
    List { rows: usize, hovered: Option<(usize, String)>, selected: Option<(usize, String)> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub what: What,
    pub name: String,
    pub rect: Rect,
    /// In the order Tab goes through them.
    pub order: i32,
    pub hovered: bool,
    pub focused: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spoken {
    pub title: String,
    /// Only what can be used: the narrator passes over the rest.
    pub parts: Vec<Said>,
}

thread_local! {
    static WANTED: Cell<bool> = const { Cell::new(false) };
    static LAST: RefCell<Option<Spoken>> = const { RefCell::new(None) };
    static KEYBOARD: Cell<bool> = const { Cell::new(false) };
}

/// `getLastInputType().isKeyboard()`, from the mixin just before a frame is drawn: Java picks the first button when a screen
/// opens and the keyboard was used last.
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

pub fn of(list: &Screen, title: String, label: impl Fn(Part) -> String, mouse: [f64; 2]) -> Spoken {
    let parts = list.usable_parts().map(|(order, part)| {
        let row = |place: usize| (place, list.row_at(place).title.clone());
        let what = match part {
            Part::Box => What::Box,
            Part::List => What::List {
                rows: list.count(),
                hovered: list.hovered(mouse).map(row),
                selected: list.selected_place().map(row),
            },
            _ => What::Button,
        };
        let hovered = match &what {
            What::List { hovered, .. } => hovered.is_some(),
            _ => list.over(part, mouse),
        };
        Said { what, name: label(part), rect: list.rect(part), order: order as i32, hovered, focused: list.focus() == Some(part) }
    });
    Spoken { title, parts: parts.collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biomes::Row;
    use crate::list::{Purse, Way};

    #[test]
    fn the_narrator_hears_what_can_be_used() {
        let row = |name: &str| Row { id: format!("minecraft:{name}"), title: name.into(), name: name.into(), ..Row::default() };
        let rows = vec![row("Plains"), row("Forest")];
        let mut list = Screen::new([427, 240], rows, None, Purse { levels: 0, infinite: true }, true, true);
        let middle = [f64::from(list.row_left() + 100), 70.0];
        let hear = |list: &Screen, mouse| of(list, "Select Biome".into(), |part| format!("{part:?}"), mouse);
        let names = |spoken: &Spoken| spoken.parts.iter().map(|part| part.name.clone()).collect::<Vec<_>>();
        let first = hear(&list, middle);
        assert_eq!(names(&first), ["Sort", "Cancel", "Box", "List"]);
        assert_eq!(first.parts[3].what, What::List { rows: 2, hovered: Some((0, "Forest".into())), selected: None });
        assert!(first.parts[3].hovered && !first.parts[3].focused);
        list.click(middle, 0, 0);
        list.arrow(Way::Down);
        list.tick();
        let then = hear(&list, [0.0, 0.0]);
        assert_eq!(names(&then), ["Search", "Sort", "Cancel", "Box", "List"]);
        assert_eq!(then.parts[4].what, What::List { rows: 2, hovered: None, selected: Some((1, "Plains".into())) });
        assert!(then.parts[4].focused && !then.parts[4].hovered);
    }

    #[test]
    fn nothing_is_made_when_nobody_listens() {
        take(false);
        say(|| panic!("the narrator is off"));
        assert_eq!(take(true), None);
        say(Spoken::default);
        assert_eq!(take(true), Some(Spoken::default()));
    }
}
