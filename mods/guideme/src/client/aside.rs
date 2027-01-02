//! The screen that a guide opened over. The mixin `src/mixins/aside.rs` takes it apart and puts it back.
use mod_api::ClientHost;
use std::cell::Cell;

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Put,
    Back,
    /// Whether a lectern's book that was put aside can still be read. The server closes everything when it can't.
    Look,
    /// What was typed in a chat that never comes back.
    Draft(String),
}

thread_local! {
    static WISH: Cell<Option<Wish>> = const { Cell::new(None) };
}

/// For the mixin: what is wished with the call that runs now.
pub fn wished() -> Option<Wish> {
    WISH.take()
}

/// The mixin stands in place of this call, and only while something is wished.
pub fn wish(host: &mut dyn ClientHost, wish: Wish) -> bool {
    WISH.set(Some(wish));
    let answer = host.mod_screen_open(crate::ID);
    WISH.set(None);
    answer
}
