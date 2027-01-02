//! What the lower part of the game asks of this mod's pieces in the higher part, which it can't name.
use std::any::Any;
use std::sync::OnceLock;

static DOOR: OnceLock<Box<dyn Any + Send + Sync>> = OnceLock::new();

/// Leaves the function that answers.
pub fn leave(answers: impl Any + Send + Sync) {
    let _ = DOOR.set(Box::new(answers));
}

/// The function that answers, of this very kind.
pub fn answers<T: Any>() -> Option<&'static T> {
    DOOR.get()?.downcast_ref()
}
