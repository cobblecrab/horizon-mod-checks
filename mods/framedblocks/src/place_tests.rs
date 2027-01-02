use super::{At, answer, by_yaw};
use crate::cut::Dir;

use crate::tables::{Block, tables};
use std::fmt::Write;

const POINTS: [f64; 8] = [0.0, 0.0625, 0.1875, 0.3, 0.5, 0.7, 0.8125, 0.95];
const YAWS: [f32; 8] = [0.0, 37.3, 100.0, 135.0, -170.0, -45.0, 225.1, 290.0];

/// How `block` is put down by 6144 clicks, in the order of `tools/framedblocks/dump/Places.java`.
fn clicks(block: &Block, water: bool) -> Vec<Option<Option<u16>>> {
    let pos = [5, if water { 101 } else { 100 }, 7];
    let mut all = Vec::new();
    for side in Dir::ALL {
        for a in POINTS {
            for c in POINTS {
                for yaw in YAWS {
                    for sneaks in [false, true] {
                        let near = if side.positive() { 0.0 } else { 1.0 };
                        let offset = [[near, a, c], [a, near, c], [a, c, near]][side.axis()];
                        let hit = std::array::from_fn(|i| f64::from(pos[i]) + offset[i]);
                        let looks = by_yaw(yaw);
                        all.push(answer(block, &At { around: None, pos, side, hit, yaw, looks, sneaks, water, replaces: false }));
                    }
                }
            }
        }
    }
    all
}

/// Writes them all down, to compare with what real Java says: `FRAMED_PLACES=<folder> cargo test -- --ignored places`.
#[test]
#[ignore = "writes files, for tools/framedblocks/places.py"]
fn write_places() {
    let folder = std::path::PathBuf::from(std::env::var("FRAMED_PLACES").expect("a folder"));
    for (name, water) in [("places.txt", false), ("places-water.txt", true)] {
        let mut out = String::new();
        for block in &tables().blocks {
            out += block.id;
            for answer in clicks(block, water) {
                match answer {
                    None => out += " ?",
                    Some(None) => out += " -",
                    Some(Some(state)) => write!(out, " {state}").expect("text"),
                }
            }
            out += "\n";
            for state in 0..block.states {
                let all: Vec<_> = block.properties.iter().map(|p| format!("{}={}", p.name, block.get(state, p.name).unwrap_or(""))).collect();
                write!(out, "{};", all.join(",")).expect("text");
            }
            out += "\n";
        }
        std::fs::write(folder.join(name), out).expect("written");
    }
}
