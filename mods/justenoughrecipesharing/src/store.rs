//! The recipes that were shared, the newest 50 (`ClientRecipeShareManager.DRAWABLES`).
use crate::message::Id;

/// `MAX_SHARED_RECIPES`.
const MOST: usize = 50;

/// Looking at one counts as using it, and the one that wasn't used for the longest time goes first.
pub struct Store<T>(Vec<(Id, T)>);

impl<T> Default for Store<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Store<T> {
    pub fn add(&mut self, id: Id, shared: T) {
        self.0.retain(|(other, _)| *other != id);
        self.0.push((id, shared));
        if self.0.len() > MOST {
            self.0.remove(0);
        }
    }
    pub fn get(&mut self, id: Id) -> Option<&mut T> {
        let at = self.0.iter().rposition(|(other, _)| *other == id)?;
        self.0[at..].rotate_left(1);
        self.0.last_mut().map(|(_, shared)| shared)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_one_that_wasnt_looked_at_goes_first() {
        let mut store = Store::default();
        for id in 0..50 {
            store.add(id, id * 10);
        }
        assert_eq!(store.get(0), Some(&mut 0));
        store.add(50, 500);
        assert_eq!(store.get(1), None);
        for id in [0, 2, 3, 49, 50] {
            assert_eq!(store.get(id), Some(&mut (id * 10)));
        }
        store.add(51, 510);
        assert_eq!(store.get(4), None);
    }
}
