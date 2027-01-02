//! The pieces of a building that a command or a jigsaw block puts down now, on this thread. The game only tells a feature where
//! it stands, and one that stands for a piece needs the rest too. In new land it finds that among the structures of the land,
//! but one from a command isn't there.
use std::cell::RefCell;
use std::collections::VecDeque;

use crate::land::At;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    /// Quarter turns to the right.
    pub turn: usize,
    pub waterlogging: bool,
    /// The middle of the first piece's floor: the place Java calls the start of a structure.
    pub pivot: At,
    pub matches_terrain: bool,
    pub keep_jigsaws: bool,
    /// Where blocks may go: from the first to the last, both included.
    pub open: [At; 2],
}

/// The name of the feature that stands for a piece, its place, and the rest.
pub type Step = (String, At, Placing);

thread_local! {
    static STEPS: RefCell<VecDeque<Step>> = const { RefCell::new(VecDeque::new()) };
}

/// These come now, in this order. The game's own features among them don't matter.
pub fn expect(steps: Vec<Step>) {
    STEPS.set(steps.into_iter().filter(|(name, ..)| name.starts_with(crate::jigsaw::PART)).collect());
}

/// The next one that comes, if it's this one.
pub fn next(name: &str, at: At) -> Option<Placing> {
    STEPS.with_borrow_mut(|steps| {
        let place = steps.iter().position(|(other, there, _)| other == name && *there == at)?;
        steps.drain(..=place).next_back().map(|(.., placing)| placing)
    })
}

/// Whether a place is in there.
pub fn within([low, high]: [At; 2], at: At) -> bool {
    (0..3).all(|n| (low[n]..=high[n]).contains(&at[n]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_brings_its_pieces_in_order() {
        let name = |n: u32| format!("{}/{n}", crate::jigsaw::PART);
        let placing = |turn| Placing {
            turn,
            waterlogging: true,
            pivot: [0; 3],
            matches_terrain: false,
            keep_jigsaws: false,
            open: [[0, -64, 16], [15, 319, 31]],
        };
        let at = [3, 70, 20];
        expect(vec![(name(1), at, placing(0)), ("minecraft:oak".into(), at, placing(1)), (name(2), at, placing(2)), (name(1), at, placing(3))]);
        assert_eq!(next("minecraft:oak", at), None);
        assert_eq!(next(&name(1), at).unwrap().turn, 0);
        // The second one failed before it got here.
        assert_eq!(next(&name(1), [3, 71, 20]), None);
        assert_eq!(next(&name(1), at).unwrap().turn, 3);
        assert_eq!(next(&name(2), at), None);
        let open = placing(0).open;
        assert!(within(open, [0, -64, 31]) && within(open, [15, 319, 16]));
        assert!(!within(open, [16, 0, 16]) && !within(open, [0, -65, 16]) && !within(open, [0, 0, 32]));
    }
}
