//! Who has a table open. What is in it are the game's own things, which only the code inside the game knows: here it is a
//! closed box. It is kept here because there is just one of this crate, whatever thread a player's region runs on.
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

static OPEN: Mutex<BTreeMap<u128, Box<dyn Any + Send>>> = Mutex::new(BTreeMap::new());

pub fn keep<T: Any + Send>(player: u128, table: Box<T>) {
    OPEN.lock().unwrap().insert(player, table);
}

pub fn take<T: Any + Send>(player: u128) -> Option<Box<T>> {
    OPEN.lock().unwrap().remove(&player)?.downcast().ok()
}

pub fn with<T: Any + Send, R>(player: u128, look: impl FnOnce(&mut T) -> R) -> Option<R> {
    OPEN.lock().unwrap().get_mut(&player)?.downcast_mut().map(look)
}

/// Whether `player` has a table open.
pub fn has(player: u128) -> bool {
    OPEN.lock().unwrap().contains_key(&player)
}

pub fn none() -> bool {
    OPEN.lock().unwrap().is_empty()
}

/// The fuel a player's own screen counts with while it works out a click. `NONE` when no table is open.
static PREDICTED: AtomicI32 = AtomicI32::new(NONE);
const NONE: i32 = i32::MIN;

pub fn predict(fuel: Option<i32>) {
    PREDICTED.store(fuel.unwrap_or(NONE), Ordering::Relaxed);
}

pub fn predicted() -> Option<i32> {
    Some(PREDICTED.load(Ordering::Relaxed)).filter(|&fuel| fuel != NONE)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_table_is_kept_until_it_is_taken() {
        super::keep(7, Box::new(5_i32));
        assert_eq!(super::with(7, |it: &mut i32| std::mem::replace(it, 6)), Some(5));
        assert!(super::has(7));
        assert_eq!(super::take::<i32>(7).as_deref(), Some(&6));
        assert!(!super::has(7));
        assert_eq!(super::take::<i32>(7), None);
    }
}
