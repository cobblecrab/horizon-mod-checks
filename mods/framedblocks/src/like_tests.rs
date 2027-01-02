use super::{Also, There, also, waits};
use crate::camo::Camo;
use crate::cut::Dir;
use crate::frame::Frame;
use crate::tables::tables;
use std::collections::BTreeMap;
use std::sync::Arc;

use mod_api::{BlockSoundCause, BlockState, BlockStateRecord};

/// What Java says of a block in a frame.
#[derive(Default)]
struct Facts {
    fire: (i32, i32),
    lava: u8,
    feeds: u8,
    strength: f32,
    slip: f32,
    color: u8,
    beam: Option<u32>,
    /// Whether the wither and the dragon leave it alone.
    spared: [bool; 2],
}

/// Every answer of real Java, written by `tools/framedblocks/dump/Like.java`: `FRAMED_LIKE=<file> cargo test -- --ignored like`.
#[test]
#[ignore = "needs what real Java answered"]
fn like_java() {
    let said = std::fs::read_to_string(std::env::var("FRAMED_LIKE").expect("a file")).expect("read");
    let key = mod_api::__private::parts_installation::block_key(1);
    let camo = |number: u16| -> BlockState { BlockStateRecord::new(key, number).into() };
    let (mut facts, mut colors) = (vec![Facts::default()], [None; 64]);
    let (mut block, mut asked) = (&tables().blocks[0], 0);
    let mut wrong: BTreeMap<(&str, &str), (usize, String)> = BTreeMap::new();
    let sides = |test: &dyn Fn(Dir) -> bool| Dir::ALL.into_iter().filter(|dir| test(*dir)).fold(0, |all, dir| all | 1 << dir as u8);
    for line in said.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let number = |word: &str| word.parse::<f32>().expect("a number");
        let answers = |all: &str| {
            let all: Vec<&str> = all.split(',').collect();
            Facts {
                fire: (number(all[0]) as i32, number(all[1]) as i32),
                lava: number(all[2]) as u8,
                feeds: number(all[3]) as u8,
                strength: number(all[5]),
                slip: number(all[6]),
                color: number(all[7]) as u8,
                spared: [all[9] == "0", all[10] == "0"],
                beam: all[8].parse::<i32>().ok().map(|c| c as u32 & 0xFF_FFFF),
            }
        };
        match words[0] {
            "in" => facts.push(answers(words[3])),
            "color" => {
                let [_, r, g, b] = (words[2].parse::<u32>().expect("a colour")).to_be_bytes();
                colors[words[1].parse::<usize>().expect("a number")] = Some([r, g, b]);
            }
            "block" => block = tables().block(words[1]).expect("a block"),
            "none" => {}
            // A rail that nothing held is gone.
            _ if words[1].is_empty() || words[1].contains("level=") => {}
            _ => {
                let java = answers(words[2]);
                let state: BTreeMap<&str, &str> = words[1].split(',').filter_map(|p| p.split_once('=')).collect();
                let own = block.state(|name| state.get(name).copied());
                let put: Vec<u16> = words[0].split(',').map(|n| n.parse().expect("a number")).collect();
                let camos = [put[0], put[1]].map(|n| (n > 0).then(|| Camo::block(camo(n))));
                let there = There { block, own, frame: Arc::new(Frame { camos, reinforced: put[2] == 1, ..Frame::default() }) };
                let of = |state: BlockState| &facts[usize::from(state.ordinal())];
                let ours = Facts {
                    fire: there.fire(|camo| of(camo).fire),
                    lava: sides(&|side| there.lava(side, |camo| of(camo).lava != 0)),
                    feeds: sides(&|side| there.on_side(side).is_some_and(|camo| of(camo).feeds != 0)),
                    strength: there.resistance(|camo| of(camo).strength),
                    slip: super::slippery(block, own, [0, 1].map(|half: usize| Some(of(there.frame.camos[half].as_ref()?.state).slip)), block.friction),
                    color: there.map_color(|camo| of(camo).color, |id| colors[usize::from(id)]).unwrap_or(block.map_color),
                    beam: there.beam(|camo| of(camo).beam),
                    spared: [0, 1].map(|by| there.spared(|camo| camo.map_or(&facts[2], of).spared[by])),
                };
                asked += 1;
                let same = [
                    ("fire", ours.fire == java.fire),
                    ("lava", ours.lava == java.lava),
                    ("feeds fire", ours.feeds == java.feeds),
                    ("explosion", ours.strength == java.strength),
                    ("friction", ours.slip == java.slip),
                    ("map colour", ours.color == java.color),
                    ("beam", ours.beam == java.beam),
                    ("breaking", ours.spared == java.spared),
                ];
                for (what, _) in same.into_iter().filter(|(_, same)| !same) {
                    let told = || format!("{line} | {:?} {} {} {} {} {} {:?}", ours.fire, ours.lava, ours.feeds, ours.strength, ours.slip, ours.color, ours.beam);
                    wrong.entry((what, block.id)).or_insert_with(|| (0, told())).0 += 1;
                }
            }
        }
    }
    println!("asked {asked}");
    for ((what, id), (count, first)) in &wrong {
        println!("{what} {id} {count}\n   {first}");
    }
    assert!(asked > 0 && wrong.is_empty());
}

/// A server plays the sounds of a tick at its end: what waits there for its first sound doesn't lose it to the next double frame.
#[test]
fn two_double_frames_in_one_tick_both_keep_their_second_sound() {
    let new = |server: bool, x: i32, first: &str, second: &str| Also {
        server,
        thread: std::thread::current().id(),
        pos: [x, -300, 0],
        left: 2,
        first: (first.into(), 1.0, 1.0),
        second: (second.into(), 1.0, 1.0),
        cause: BlockSoundCause::Place,
        by: None,
    };
    let second = |server: bool, x: i32, first: &str| also(server, [f64::from(x) + 0.5, -299.5, 0.5], first, 1.0).map(|found| found.0.to_string());
    waits(new(true, 0, "wood", "wool"));
    waits(new(true, 3, "sand", "honey"));
    waits(new(false, 6, "stone", "glass"));
    // Of the player's own game only the newest waits, and it takes nothing from the server's.
    waits(new(false, 9, "stone", "snow"));
    assert_eq!(second(true, 0, "wood").as_deref(), Some("wool"));
    assert_eq!(second(true, 3, "sand").as_deref(), Some("honey"));
    assert_eq!(second(false, 6, "stone"), None);
    assert_eq!(second(false, 9, "stone").as_deref(), Some("snow"));
}
