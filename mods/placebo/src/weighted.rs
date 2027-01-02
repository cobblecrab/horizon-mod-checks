//! `WeightedDynamicRegistry`: picking one thing by chance, where luck makes the good ones likelier.
use std::sync::Arc;

use mod_api::{Identifier, RandomSource, feature};

use crate::registry::{Loaded, Set};

/// Where chance comes from: any random of the game, or what a feature of a world gets.
pub trait Chance {
    /// From 0 up to `bound`, which isn't one of them.
    fn below(&mut self, bound: i32) -> i32;
    /// From 0 up to 1, which isn't one of them.
    fn part(&mut self) -> f32;
}

impl<R: RandomSource> Chance for R {
    fn below(&mut self, bound: i32) -> i32 {
        self.next_int_bound(bound).unwrap_or(0)
    }

    fn part(&mut self) -> f32 {
        self.next_float()
    }
}

impl Chance for dyn feature::RandomSource + '_ {
    fn below(&mut self, bound: i32) -> i32 {
        self.next_int_bound(bound)
    }

    fn part(&mut self) -> f32 {
        self.next_float()
    }
}

/// `ILuckyWeighted`.
pub trait Lucky {
    fn weight(&self) -> i32;
    fn quality(&self) -> f32;

    /// How likely it is with this much luck.
    fn weight_with(&self, luck: f32) -> i32 {
        self.weight().wrapping_add((luck * self.quality()) as i32).max(0)
    }
}

/// `IDimensional`: only for some dimensions, or for all when none is named.
pub trait Dimensional {
    fn dimensions(&self) -> &[Identifier];

    fn is_for(&self, dimension: &Identifier) -> bool {
        self.dimensions().is_empty() || self.dimensions().contains(dimension)
    }
}

/// For [`crate::registry::Registry::checked`].
pub fn check<T: Lucky>(thing: &T) -> Result<(), String> {
    if thing.quality() < 0.0 {
        return Err("Item may not have negative quality!".into());
    }
    if thing.weight() < 0 {
        return Err("Item may not have negative weight!".into());
    }
    Ok(())
}

/// `WeightedList.getRandom`: one draw, and none when nothing weighs anything.
pub fn pick<T>(random: &mut (impl Chance + ?Sized), things: impl IntoIterator<Item = (T, i32)>) -> Option<T> {
    let things: Vec<(T, i32)> = things.into_iter().filter(|(_, weight)| *weight > 0).collect();
    let total: i32 = things.iter().map(|(_, weight)| weight).sum();
    if total == 0 {
        return None;
    }
    let mut left = random.below(total);
    things.into_iter().find_map(|(thing, weight)| {
        left -= weight;
        (left < 0).then_some(thing)
    })
}

/// One of everything that `fits`.
pub fn pick_from<T: Lucky>(loaded: &Loaded<T>, random: &mut (impl Chance + ?Sized), luck: f32, fits: impl Fn(&Identifier, &T) -> bool) -> Option<Arc<T>> {
    pick(random, loaded.iter().filter(|(id, thing)| fits(id, thing)).map(|(_, thing)| (thing.clone(), thing.weight_with(luck))))
}

/// One of a tag, or of some ids.
pub fn pick_from_set<T: Lucky>(loaded: &Loaded<T>, set: &Set, random: &mut (impl Chance + ?Sized), luck: f32) -> Option<Arc<T>> {
    pick_from(loaded, random, luck, |id, _| set.contains(loaded, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::LegacyRandom;

    struct Set(i32, f32);

    impl Lucky for Set {
        fn weight(&self) -> i32 {
            self.0
        }

        fn quality(&self) -> f32 {
            self.1
        }
    }

    /// What the original picked in Java with the same random, `RandomSource.create(99)`, from the same sets in the same order.
    #[test]
    fn picks_what_java_picks() {
        let names = ["w4", "w3", "full", "a", "zero", "b", "w0", "w2", "w1"];
        let sets = [Set(1, 0.0), Set(7, 0.4), Set(0, 0.0), Set(5, 0.0), Set(0, 0.0), Set(10, 2.5), Set(3, 0.0), Set(1, 5.0), Set(1, 1.0)];
        for (luck, java) in [
            (0.0, "a w3 w0 w3 a b w2 b w4 w1 w4 w3 w0 w3 w2 b b b a w2 w3 a b w3 w0 w3 a w1 w3 w0"),
            (2.0, "b b b w3 w0 b w2 b w3 w1 b w2 b w0 b b w0 b w2 w4 b b w4 b w1 w2 w2 w0 b w2"),
            (-9.0, "w3 w3 w0 a w3 a a a w3 w0 w0 w3 w3 a a a w3 a a w3 a w3 a w0 a a w0 a w3 a"),
        ] {
            let mut random = LegacyRandom::new(99);
            let ours: Vec<&str> = (0..30)
                .filter_map(|_| pick(&mut random, names.iter().zip(&sets).map(|(name, set)| (*name, set.weight_with(luck)))))
                .collect();
            assert_eq!(ours.join(" "), java, "with {luck} luck");
        }
    }
}
