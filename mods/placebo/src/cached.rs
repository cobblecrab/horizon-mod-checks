//! `CachedObject`: what was worked out from a stack, kept until the stack is another one.
//!
//! In Java it lies on the stack itself. A stack here is a copy each time it's asked for, so it's kept by what the stack holds.
use std::{
    collections::HashMap,
    hash::Hash,
    sync::{Arc, Mutex, PoisonError},
};

/// `K` is everything the answer depends on, such as the saved form of the components it reads.
pub struct Cached<K, T> {
    known: Mutex<HashMap<K, Arc<T>>>,
    most: usize,
}

impl<K: Eq + Hash, T> Cached<K, T> {
    /// Forgets everything when there are more than `most`.
    pub fn new(most: usize) -> Self {
        Self { known: Mutex::new(HashMap::new()), most }
    }

    pub fn get(&self, key: K, work_out: impl FnOnce(&K) -> T) -> Arc<T> {
        if let Some(known) = self.known.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
            return known.clone();
        }
        // Without the lock: working it out may need another of these.
        let new = Arc::new(work_out(&key));
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if known.len() >= self.most {
            known.clear();
        }
        known.insert(key, new.clone());
        new
    }

    pub fn reset(&self) {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worked_out_once() {
        let cached = Cached::new(2);
        assert_eq!(*cached.get(1, |_| "a"), "a");
        assert_eq!(*cached.get(1, |_| "b"), "a");
        cached.get(2, |_| "c");
        cached.get(3, |_| "d");
        assert_eq!(*cached.get(1, |_| "e"), "e");
        cached.reset();
        assert_eq!(*cached.get(1, |_| "f"), "f");
    }
}
