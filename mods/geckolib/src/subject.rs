//! The thing that moves: a block, a mob, an item. In Java that's the `GeoAnimatable` itself.
use std::any::Any;

/// What a mod shows GeckoLib of the thing it draws, once for every frame.
pub trait Subject: Any {
    /// Answers questions of formulas, such as `query.health`. `None` when this thing has no answer.
    fn query(&self, _name: &str) -> Option<f64> {
        None
    }
}

impl dyn Subject + '_ {
    /// The mod's own type back.
    pub fn downcast<T: Subject>(&self) -> Option<&T>
    where
        Self: 'static,
    {
        (self as &dyn Any).downcast_ref()
    }
}

/// Something without anything to ask.
impl Subject for () {}
