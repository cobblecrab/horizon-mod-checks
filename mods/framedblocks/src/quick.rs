//! Walking on frames without a look into each of them, for as long as nobody can walk through any.
//!
//! In Java a frame asks the setting first and what it keeps second. Horizon asks what a block keeps for every block that says so, and a
//! block says so once, for good. So the game gets two tables of what stops somebody: its own, and one where only the hammered frames say
//! so. Which of the two it uses follows the setting, tick by tick: `game/quick.rs`.
use crate::{bent, settings, tables::tables};

/// Whether each frame has to be asked.
pub fn asks() -> bool {
    settings::server().intangibility
}

/// The names of the blocks that only have to be asked because somebody might walk through them.
pub fn quiet() -> impl Iterator<Item = &'static str> {
    tables().blocks.iter().filter(|block| block.can_be_intangible() && !bent::is_bent(block)).map(|block| block.id)
}

const KEY: &[u8] = b"\x0b\x00\x13block_entity_shapes";

/// Takes the states that `quiet` names out of the list in the game's own file, without another length for it: one that stays is written
/// again in their place, and counts once.
pub fn without(file: &mut [u8], quiet: impl Fn(u32) -> bool) -> Option<()> {
    let mut found = file.windows(KEY.len()).enumerate().filter(|(_, part)| *part == KEY).map(|(at, _)| at + KEY.len());
    let (start, None) = (found.next()?, found.next()) else { return None };
    let number = |file: &[u8], at: usize| Some(u32::from_be_bytes(file.get(at..at + 4)?.try_into().ok()?));
    let count = number(file, start)? as usize;
    let states = (0..count).map(|i| number(file, start + 4 + i * 4)).collect::<Option<Vec<_>>>()?;
    let stays = *states.iter().find(|state| !quiet(**state))?;
    for i in (0..count).filter(|i| quiet(states[*i])) {
        file[start + 4 + i * 4..][..4].copy_from_slice(&stays.to_be_bytes());
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(states: &[u32]) -> Vec<u8> {
        let mut file = [b"before", KEY, &(states.len() as u32).to_be_bytes()].concat();
        file.extend(states.iter().flat_map(|state| state.to_be_bytes()));
        file.extend(b"after");
        file
    }

    #[test]
    fn only_the_hammered_ones_stay() {
        let mut own = file(&[7, 8, 300, 301]);
        assert_eq!(without(&mut own, |state| state != 300), Some(()));
        assert_eq!(own, file(&[300, 300, 300, 300]));
    }

    #[test]
    fn a_file_that_looks_different_stays_as_it_is() {
        for mut own in [b"nothing in here".to_vec(), file(&[7, 8]), [file(&[1, 2]), file(&[1, 2])].concat(), file(&[1, 2])[..KEY.len() + 12].to_vec()] {
            let before = own.clone();
            assert_eq!(without(&mut own, |_| true), None);
            assert_eq!(own, before);
        }
    }

    #[test]
    fn hammered_frames_are_never_quiet() {
        let quiet: Vec<_> = quiet().collect();
        assert!(quiet.len() > 100 && tables().blocks.iter().filter(|block| bent::is_bent(block)).all(|block| !quiet.contains(&block.id)));
    }
}
