//! The creative inventory sends compasses back when it opens.
//!
//! `CreativeModeInventoryScreen` starts listening to the player's own menu, which at once names every slot that changed since it last
//! looked (`AbstractContainerMenu.addSlotListener`), and each goes to the server as a new item. The search held on to the old one, so its
//! answer never arrives.
//!
//! From our own Explorer's Compass (be2e03b5).

/// What a menu remembers of its slots (`lastSlots`), as the game counts them: 36 slots, the other hand, the armour from the head down.
/// `P` is whose menu it is. A new player has a new one.
pub struct Opened<P, T> {
    open: bool,
    whose: Option<P>,
    last: Vec<Option<T>>,
}

impl<P: PartialEq, T: PartialEq + Clone> Opened<P, T> {
    pub const fn new() -> Self {
        Self { open: false, whose: None, last: Vec::new() }
    }

    /// Whether the creative inventory opened or closed since the last time this was asked.
    pub fn turned(&mut self, open: bool) -> bool {
        std::mem::replace(&mut self.open, open) != open
    }

    /// Looks at all slots. Gives those that changed, with the number each has in the player's menu.
    pub fn look(&mut self, whose: P, now: Vec<Option<T>>) -> Vec<(i16, T)> {
        if self.whose.as_ref() != Some(&whose) {
            self.last.clear();
            self.whose = Some(whose);
        }
        let last = std::mem::replace(&mut self.last, now);
        let changed = |(at, stack): (usize, &Option<T>)| {
            let same = last.get(at).unwrap_or(&None) == stack;
            stack.clone().filter(|_| !same).map(|stack| (menu_slot(at), stack))
        };
        self.last.iter().enumerate().filter_map(changed).collect()
    }
}

impl<P: PartialEq, T: PartialEq + Clone> Default for Opened<P, T> {
    fn default() -> Self {
        Self::new()
    }
}

fn menu_slot(at: usize) -> i16 {
    let slot = match at {
        0..=8 => 36 + at,
        36 => 45,
        37.. => at - 32,
        _ => at,
    };
    slot as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(filled: &[(usize, &'static str)]) -> Vec<Option<&'static str>> {
        let mut slots = vec![None; 41];
        for &(at, what) in filled {
            slots[at] = Some(what);
        }
        slots
    }

    #[test]
    fn a_changed_slot_goes_back_once() {
        let mut opened = Opened::new();
        assert_eq!(opened.look(1, slots(&[(0, "searching"), (9, "found")])), [(36, "searching"), (9, "found")]);
        assert_eq!(opened.look(1, slots(&[(0, "searching"), (9, "searching")])), [(9, "searching")]);
        assert_eq!(opened.look(1, slots(&[(0, "searching")])), []);
        // After a death or in another dimension the player is a new one.
        assert_eq!(opened.look(2, slots(&[(0, "searching")])), [(36, "searching")]);
    }

    #[test]
    fn slots_have_the_numbers_of_the_players_menu() {
        assert_eq!([0, 8, 9, 35, 36, 37, 40].map(menu_slot), [36, 44, 9, 35, 45, 5, 8]);
    }

    #[test]
    fn only_opening_and_closing_count() {
        let mut opened = Opened::<u8, u8>::new();
        assert_eq!([false, true, true, false, false].map(|open| opened.turned(open)), [false, true, false, true, false]);
    }
}
