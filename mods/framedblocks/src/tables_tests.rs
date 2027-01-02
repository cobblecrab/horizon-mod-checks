use super::tables;
use crate::cut::Dir;

#[test]
fn everything_is_there() {
    let tables = tables();
    assert_eq!(tables.blocks.len(), 255);
    assert_eq!(tables.blocks.iter().map(|b| usize::from(b.states)).sum::<usize>(), 89_912);
    let slab = tables.block("framedblocks:framed_slab").expect("the slab");
    let bottom = slab.default_state();
    let top = slab.with(bottom, "top", "true");
    assert_ne!(bottom, top);
    assert_eq!(slab.get(top, "top"), Some("true"));
    assert_eq!(tables.shapes[usize::from(slab.shape(bottom))], [[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]]);
    assert_eq!(tables.shapes[usize::from(slab.shape(top))], [[0.0, 0.5, 0.0, 1.0, 1.0, 1.0]]);
    assert_eq!(slab.full_sides(bottom), 1 << Dir::Down as u8);
}

#[test]
fn a_half_slab_side_hides_the_same_half() {
    let tables = tables();
    let number = tables.number("framedblocks:framed_slab").expect("the slab");
    let slab = &tables.blocks[usize::from(number)];
    let bottom = slab.default_state();
    let top = slab.with(bottom, "top", "true");
    assert!(tables.covers((number, bottom), (number, bottom), Dir::North));
    assert!(!tables.covers((number, bottom), (number, top), Dir::North));
    assert!(!tables.covers((number, bottom), (number, bottom), Dir::Up));
}

#[test]
fn chains_have_to_be_the_same() {
    let tables = tables();
    let number = tables.number("framedblocks:framed_chain").expect("the chain");
    let chain = &tables.blocks[usize::from(number)];
    let state = chain.with(chain.default_state(), "axis", "y");
    assert!(tables.covers((number, state), (number, state), Dir::Up));
    assert!(!tables.covers((number, state), (number, chain.with(state, "waterlogged", "true")), Dir::Up));
}

/// A state's number was cut short before it was split up: in blocks with many states, some looked like another one.
#[test]
fn every_state_is_read_as_it_is_written() {
    for block in &tables().blocks {
        for state in 0..block.states {
            assert_eq!(block.state(|name| block.get(state, name)), state, "{}", block.id);
        }
    }
}

/// Every turn of every state as in real Java, written by `tools/framedblocks/turns.py`: `FRAMED_TURNS=<file> cargo test -- --ignored turns`.
/// The numbers of two turns were the same once: a quarter turn did what the mirror does.
#[test]
#[ignore = "needs what real Java answered"]
fn turns_java() {
    let said = std::fs::read_to_string(std::env::var("FRAMED_TURNS").expect("a file")).expect("read");
    let mut asked = 0;
    for line in said.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let block = tables().block(words[0]).expect("a block");
        let state = |text: &str| {
            let all: Vec<(&str, &str)> = text.split(',').filter_map(|p| p.split_once('=')).collect();
            block.state(|name| all.iter().find(|(n, _)| *n == name).map(|(_, v)| *v))
        };
        let own = state(words[2]);
        let turn: usize = words[1].parse().expect("a turn");
        assert_eq!(block.turned(own, turn), state(words[3]), "{line}");
        if let Some(tell) = words.get(4) {
            let inside = match *tell { "D" => None, "F" => Some(false), _ => Some(true) };
            assert_eq!(block.turns_inside(own, turn), inside, "{line}");
        }
        asked += 1;
    }
    println!("{asked} turns");
}

/// Which half a click hits, for clicks by chance on every double block, as in real Java (`/fbhalf` of
/// `tools/framedblocks/dump/Snap.java`): `FRAMED_HALVES=<file> cargo test -- --ignored halves`.
#[test]
#[ignore = "needs what real Java answered"]
fn halves_java() {
    use crate::halves::{Click, second};
    let said = std::fs::read_to_string(std::env::var("FRAMED_HALVES").expect("a file")).expect("read");
    let (mut asked, mut off) = (0, std::collections::BTreeMap::<&str, usize>::new());
    for line in said.lines().filter(|line| !line.starts_with('#')) {
        let words: Vec<&str> = line.split(' ').collect();
        let (id, state) = words[0].split_once('[').expect("a state");
        let block = tables().block(id).expect("a block");
        let all: Vec<(&str, &str)> = state.trim_end_matches(']').split(',').filter_map(|p| p.split_once('=')).collect();
        let state = block.state(|name| all.iter().find(|(n, _)| *n == name).map(|(_, v)| *v));
        let point = |at: usize| {
            let mut all = words[at].split(',').map(|v| v.parse::<f64>().expect("a number"));
            std::array::from_fn(|_| all.next().expect("three"))
        };
        let click = Click { pos: [3, 4, 5], side: crate::place::dir(words[1]), hit: point(2), eye: point(3), look: point(4) };
        asked += 1;
        if second(block, state, 8, &click) != (words[5] == "1") {
            let times = off.entry(id).or_default();
            *times += 1;
            if *times == 1 {
                println!("{line}");
            }
        }
    }
    println!("{asked} clicks");
    assert!(off.is_empty(), "{off:?}");
}
