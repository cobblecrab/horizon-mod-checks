//! `SpecialTooltipItem`: Shift and the wheel over such an item go through the pages of its tooltip.
use std::{
    collections::HashSet,
    sync::{
        Mutex, PoisonError, RwLock,
        atomic::{AtomicI32, Ordering},
    },
};

use mod_api::ItemKey;

use crate::color::ticks;

static ITEMS: RwLock<Option<HashSet<ItemKey>>> = RwLock::new(None);
static PAGE: AtomicI32 = AtomicI32::new(0);
/// Whether the last tooltip was of such an item, and when it was.
static LAST: Mutex<(bool, u64)> = Mutex::new((false, 0));

const SHIFT: u32 = 1;

/// This item's tooltip has pages.
pub fn register(item: ItemKey) {
    ITEMS.write().unwrap_or_else(PoisonError::into_inner).get_or_insert_default().insert(item);
}

/// Which of `pages` to show.
pub fn page(pages: i32) -> i32 {
    PAGE.load(Ordering::Relaxed).rem_euclid(pages)
}

pub(crate) fn shown(item: ItemKey) {
    let ours = ITEMS.read().unwrap_or_else(PoisonError::into_inner).as_ref().is_some_and(|items| items.contains(&item));
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = (ours, ticks());
}

/// True when the wheel turned a page, and then nothing else may happen.
pub(crate) fn scrolled(amount: f64, modifiers: u32) -> bool {
    let ours = *LAST.lock().unwrap_or_else(PoisonError::into_inner) == (true, ticks());
    if ours && modifiers & SHIFT != 0 {
        PAGE.fetch_add(if amount < 0.0 { 1 } else { -1 }, Ordering::Relaxed);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_go_round() {
        *LAST.lock().unwrap() = (true, ticks());
        assert!(!scrolled(1.0, 2));
        assert!(scrolled(1.0, SHIFT));
        assert_eq!(page(3), 2);
        assert!(scrolled(-1.0, SHIFT | 4) && scrolled(-1.0, SHIFT));
        assert_eq!(page(3), 1);
        *LAST.lock().unwrap() = (false, ticks());
        assert!(!scrolled(1.0, SHIFT));
    }
}
