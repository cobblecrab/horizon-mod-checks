//! The pages of a guide that were looked at, `GlobalInMemoryHistory`. It is kept until the game ends.
use crate::layout::tree::Anchor;

const MOST: usize = 100;

#[derive(Debug, Default)]
pub struct History {
    pages: Vec<Anchor>,
    at: usize,
}

impl History {
    /// The page that was opened. The same page again takes the place of the last one.
    pub fn push(&mut self, anchor: Anchor) {
        if let Some(now) = self.pages.get_mut(self.at)
            && now.page == anchor.page
        {
            *now = anchor;
            return;
        }
        self.pages.truncate(self.at + 1);
        // One more than the most stays, as in the original.
        let too_many = self.pages.len().saturating_sub(MOST);
        self.pages.drain(..too_many);
        self.at = self.pages.len();
        self.pages.push(anchor);
    }

    pub fn current(&self) -> Option<&Anchor> {
        self.pages.get(self.at)
    }

    /// The page after this one, or before it.
    pub fn peek(&self, forward: bool) -> Option<&Anchor> {
        self.pages.get(self.step(forward)?)
    }

    pub fn go(&mut self, forward: bool) -> Option<Anchor> {
        let page = self.peek(forward)?.clone();
        self.at = self.step(forward)?;
        Some(page)
    }

    fn step(&self, forward: bool) -> Option<usize> {
        if forward {
            Some(self.at + 1)
        } else {
            self.at.checked_sub(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str) -> Anchor {
        Anchor::page(name)
    }

    #[test]
    fn going_back_and_on() {
        let mut history = History::default();
        assert!(history.current().is_none() && history.go(false).is_none());
        for name in ["a", "b", "c"] {
            history.push(page(name));
        }
        assert!(history.peek(true).is_none());
        assert_eq!(history.go(false), Some(page("b")));
        assert_eq!(history.go(false), Some(page("a")));
        assert_eq!(history.go(false), None);
        assert_eq!(history.go(true), Some(page("b")));
        // Another page forgets what came after.
        history.push(page("d"));
        assert_eq!(history.go(true), None);
        assert_eq!(history.peek(false), Some(&page("b")));
    }

    #[test]
    fn the_same_page_stays_one() {
        let mut history = History::default();
        history.push(page("a"));
        let place = Anchor {
            place: Some("here".to_owned()),
            ..page("a")
        };
        history.push(place.clone());
        assert_eq!(history.current(), Some(&place));
        assert_eq!(history.peek(false), None);
    }

    #[test]
    fn the_oldest_are_forgotten() {
        let mut history = History::default();
        for name in 0..150 {
            history.push(page(&name.to_string()));
        }
        assert_eq!(history.pages.len(), 101);
        assert_eq!(history.current(), Some(&page("149")));
        assert_eq!(history.pages[0], page("49"));
    }
}
