//! What Horizon 0342a42 keeps apart from a block entity, where a mod can't reach it: all of a decorated pot and of a
//! comparator, and how long a hopper still waits. The mixins `apart_packed` and `apart_unpacked` read it just before the
//! tape is used and write it just after a package was. Both happen inside one click, on one thread.
use std::cell::RefCell;

use mod_api::{Compound, Tag};

use crate::rules::Pos;

thread_local! {
    static SEEN: RefCell<Option<(Pos, Compound)>> = const { RefCell::new(None) };
    static TO_FILL: RefCell<Option<(Pos, Compound)>> = const { RefCell::new(None) };
}

const BLOCKS: [&str; 3] = ["minecraft:decorated_pot", "minecraft:comparator", "minecraft:hopper"];

pub fn is(block: &str) -> bool {
    BLOCKS.contains(&block)
}

/// Such a block about to be packed, or none.
pub fn seen(pos: Pos, data: Option<Tag>) {
    let data = match data {
        Some(Tag::Compound(mut data)) => {
            for name in ["id", "x", "y", "z"] {
                data.remove(&name.into());
            }
            Some((pos, data))
        }
        _ => None,
    };
    SEEN.set(data);
}

pub fn saved(pos: Pos) -> Option<Compound> {
    SEEN.with_borrow(|seen| seen.as_ref().filter(|(there, _)| *there == pos).map(|(_, data)| data.clone()))
}

pub fn fill(pos: Pos, kept: Compound) {
    TO_FILL.set(Some((pos, kept)));
}

/// The block that was just unpacked, and what goes over what it has.
pub fn to_fill() -> Option<(Pos, Compound)> {
    TO_FILL.take()
}

/// Lays `over` on `under`, as Minecraft's `CompoundTag.merge` does.
pub fn merge(under: &mut Compound, over: Compound) {
    for (name, tag) in over {
        match (under.get_mut(&name), tag) {
            (Some(Tag::Compound(under)), Tag::Compound(over)) => merge(under, over),
            (_, tag) => {
                under.insert(name, tag);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map<const N: usize>(entries: [(&str, Tag); N]) -> Compound {
        entries.into_iter().map(|(name, tag)| (name.into(), tag)).collect()
    }

    #[test]
    fn a_pot_is_known_only_at_its_place_and_without_it() {
        let pot = map([("id", Tag::Int(1)), ("x", Tag::Int(1)), ("y", Tag::Int(2)), ("z", Tag::Int(3)), ("item", Tag::Int(4))]);
        seen([1, 2, 3], Some(Tag::Compound(pot)));
        assert_eq!(saved([1, 2, 3]), Some(map([("item", Tag::Int(4))])));
        assert_eq!(saved([1, 2, 4]), None);
        seen([1, 2, 3], None);
        assert_eq!(saved([1, 2, 3]), None);
    }

    #[test]
    fn a_pot_is_filled_once() {
        assert_eq!(to_fill(), None);
        fill([1, 2, 3], map([]));
        assert_eq!(to_fill(), Some(([1, 2, 3], map([]))));
        assert_eq!(to_fill(), None);
    }

    #[test]
    fn what_was_packed_wins_key_by_key() {
        let mut under = map([("a", Tag::Int(1)), ("b", Tag::compound([("c", Tag::Int(2)), ("d", Tag::Int(3))]))]);
        merge(&mut under, map([("b", Tag::compound([("d", Tag::Int(4))])), ("e", Tag::Int(5))]));
        let inner = Tag::compound([("c", Tag::Int(2)), ("d", Tag::Int(4))]);
        assert_eq!(under, map([("a", Tag::Int(1)), ("b", inner), ("e", Tag::Int(5))]));
    }
}
