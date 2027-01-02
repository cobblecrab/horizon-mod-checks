//! Where a line of text may break.
//!
//! The original asks Java's own `BreakIterator` for lines, which has other rules than Unicode's newer ones. The
//! kinds of signs (`breaks_table.rs`) and the steps below were found by asking Java 25: `tools/guideme/Breaks.java`.

use std::sync::OnceLock;

/// The kinds of signs, in the order of the columns of `STEPS`: blank, forced break, return, after a word (`!`), quote,
/// letter, before a number (`$`), bracket `(`, comma, dash, digit, other opening brackets, glue (a blank that doesn't
/// break), mark on the sign before it, invisible sign, danda, sign of Chinese or Japanese, mark on such a sign.
const KINDS: &[u8; 18] = b"SBR!\"a$(,-1[NmfdKv";

/// Which row comes next after each kind of sign. `.` ends the piece. The comments say what brings you there, in the
/// letters of `KINDS`.
const STEPS: [&[u8; 18]; 32] = [
    b"BCDEFGHFEIJFKGFLME", // A: the start
    b"BCD.........KNB..N", // B: behind `S`
    b"..............C...", // C: behind `B`
    b".C............D...", // D: behind `R`
    b"BCDEE.O.E...KNE..E", // E: behind `!`
    b"BCDEFGHFEIJFKGF.ME", // F: behind `"`
    b"BCDEEGO.EPG.KGG..E", // G: behind `a`
    b"BCDEHGHHEQJHKGH.ME", // H: behind `$`
    b"BCD.R.SR.ITRKNI..N", // I: behind `-`
    b"BCDEEGO.UPJ.KGJ..E", // J: behind `1`
    b"OCDEOGVOEWJOKGK.ME", // K: behind `N`
    b"..................", // L: behind `d`
    b"BCDEE.O.EP..KNM..E", // M: behind `K`
    b".CD..........NN..N", // N: behind `Sm`
    b"BCDEOGVOEWJOKGO.ME", // O: behind `!$`
    b"BCD...O..P..KNP..N", // P: behind `a-`
    b"BCD.R.XR.YTRKNQ..N", // Q: behind `$-`
    b"....R.RR.RTR..R...", // R: behind `-"`
    b"BCDESGZSEaJSKGS.ME", // S: behind `-$`
    b"BCDEE.O.UPT.KNT..E", // T: behind `-1`
    b"BCDEE.O.E.T.KNU..E", // U: behind `1,`
    b"bCDEOGOOEWJO.GV.ME", // V: behind `N$`
    b"BCD.R.cR.WTRKNW..N", // W: behind `N-`
    b"bCDEZGZZUdJZ.GX.ME", // X: behind `$-$`
    b"BCDEe.XRUYTRKNY..E", // Y: behind `$--`
    b"bCDEZGZZEdJZ.GZ.ME", // Z: behind `-$$`
    b"BCD.R.ZR.aTRKNa..N", // a: behind `-$-`
    b"bCD..........Nb..N", // b: behind `N$S`
    b"bCDEcGOOEWJO.Gc.ME", // c: behind `N-$`
    b"bCD.R.ZR.fTR.Nd..N", // d: behind `$-$-`
    b"BCDEe.ZRERTRKNe..E", // e: behind `$--"`
    b"bCD.R.RR.fTR.Nf..N", // f: behind `$-$--`
];

/// Here a piece can't end: these signs only belong together when a number follows.
const NO_END: u8 = b'R';

/// The first sign of each run of one kind, and its column.
fn kinds() -> &'static [(u32, u8)] {
    static BREAKS: OnceLock<Vec<(u32, u8)>> = OnceLock::new();
    BREAKS.get_or_init(|| {
        let letter = column(b'a');
        let mut all = vec![(0, letter)];
        for line in super::breaks_table::TABLE.lines() {
            let mut parts = line.split(' ');
            let kind = parts
                .next()
                .and_then(|kind| kind.bytes().next())
                .map_or(letter, column);
            let mut sign = || {
                parts
                    .next()
                    .and_then(|sign| u32::from_str_radix(sign, 16).ok())
            };
            if let (Some(first), Some(last)) = (sign(), sign()) {
                // Right after the run before it, that one's end isn't needed.
                all.pop_if(|end| end.0 == first);
                all.extend([(first, kind), (last + 1, letter)]);
            }
        }
        all
    })
}

fn column(kind: u8) -> u8 {
    KINDS.iter().position(|one| *one == kind).unwrap_or(5) as u8
}

fn kind(sign: u32) -> usize {
    let kinds = kinds();
    let after = kinds.partition_point(|run| run.0 <= sign);
    kinds
        .get(after.wrapping_sub(1))
        .map_or(5, |run| usize::from(run.1))
}

/// The signs of a text of Java, with the place behind each. A half sign alone counts as a sign.
fn signs(text: &[u16]) -> Vec<(u32, usize)> {
    let mut at = 0;
    char::decode_utf16(text.iter().copied())
        .map(|sign| {
            let sign = sign.map_or_else(|half| u32::from(half.unpaired_surrogate()), u32::from);
            at += if sign > 0xffff { 2 } else { 1 };
            (sign, at)
        })
        .collect()
}

/// Every place where a line may break, the end too.
fn breaks(text: &[u16]) -> Vec<usize> {
    let signs = signs(text);
    let mut found = Vec::new();
    let mut from = 0;
    while from < signs.len() {
        let mut end = from + 1;
        let mut row = 0;
        for (at, (sign, _)) in signs.iter().enumerate().skip(from) {
            let next = STEPS[row][kind(*sign)];
            if next == b'.' {
                break;
            }
            row = usize::from(if next < b'a' {
                next - b'A'
            } else {
                next - b'a' + 26
            });
            if next != NO_END {
                end = at + 1;
            }
        }
        found.push(signs[end - 1].1);
        from = end;
    }
    found
}

/// The last place before the end where the line may break. 0 when there is none.
pub fn last_before_end(text: &[u16]) -> usize {
    breaks(text).iter().rev().nth(1).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{breaks, last_before_end};

    fn compare(saved: &str) -> (usize, usize) {
        let mut wrong = 0;
        for line in saved.lines() {
            let (text, places) = line.split_once(' ').expect("a text and its places");
            let text: Vec<u16> = (0..text.len() / 4)
                .map(|at| u16::from_str_radix(&text[at * 4..at * 4 + 4], 16).expect("a sign"))
                .collect();
            let places: Vec<usize> = places
                .split(' ')
                .map(|at| at.parse().expect("a place"))
                .collect();
            if last_before_end(&text) != places[0] || breaks(&text) != places[1..] {
                wrong += 1;
                println!(
                    "{line}\n  ours {} {:?}",
                    last_before_end(&text),
                    breaks(&text)
                );
            }
        }
        (wrong, saved.lines().count())
    }

    #[test]
    fn breaks_where_java_does() {
        assert_eq!(compare(include_str!("breaks_java.txt")), (0, 4000));
    }

    #[test]
    fn breaks_elsewhere_where_java_does() {
        if let Ok(path) = std::env::var("GUIDEME_BREAKS") {
            let (wrong, all) = compare(&std::fs::read_to_string(path).expect("a file"));
            println!("TOTAL {wrong} of {all} differently");
        }
    }
}
