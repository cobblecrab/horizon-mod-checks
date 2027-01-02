//! The shadow under a mob with another look: how big and how dark that look says it is. As in Java, it has one size and doesn't follow the
//! mob's.
use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

/// How big and how dark it is.
type Look = [f32; 2];

/// By the mob that has another look.
static LOOKS: RwLock<BTreeMap<String, Look>> = RwLock::new(BTreeMap::new());

pub(crate) fn set(kind: &str, look: Look) {
    LOOKS.write().unwrap_or_else(PoisonError::into_inner).insert(kind.to_owned(), look);
}

/// For each of these mobs, in this order. `None` when all of them have the game's own.
pub fn of<'a>(kinds: impl Iterator<Item = &'a str>) -> Option<Vec<Option<Look>>> {
    let looks = LOOKS.read().unwrap_or_else(PoisonError::into_inner);
    if looks.is_empty() {
        return None;
    }
    let found: Vec<_> = kinds.map(|kind| looks.get(kind).copied()).collect();
    found.iter().any(Option::is_some).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_belongs_to_the_look_of_its_own_mob() {
        set("test:cow", [0.3, 0.5]);
        assert_eq!(of(["minecraft:pig", "test:cow"].into_iter()), Some(vec![None, Some([0.3, 0.5])]));
        assert_eq!(of(["minecraft:pig"].into_iter()), None);
        assert_eq!(of([].into_iter()), None);
    }
}
