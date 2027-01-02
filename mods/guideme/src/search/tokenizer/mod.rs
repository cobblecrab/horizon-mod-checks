//! Cuts a text into words: `StandardTokenizer`, by the word rules of Unicode.
#[rustfmt::skip]
mod tables;
use super::letters;
use tables::{ACTION, BLOCKS, GO, ROW, STATE, TOP};

/// How much of a text Java looks at for one word. A longer word becomes several.
const LONGEST: usize = 255;

const fn repeated<const SIZE: usize>(pairs: &[(u16, u8)]) -> [u8; SIZE] {
    let mut out = [0; SIZE];
    let (mut pair, mut at) = (0, 0);
    while pair < pairs.len() {
        let mut left = pairs[pair].0;
        while left > 0 {
            out[at] = pairs[pair].1;
            at += 1;
            left -= 1;
        }
        pair += 1;
    }
    assert!(at == SIZE);
    out
}

const fn repeated_signed<const SIZE: usize>(pairs: &[(u16, i8)]) -> [i8; SIZE] {
    let mut out = [0; SIZE];
    let (mut pair, mut at) = (0, 0);
    while pair < pairs.len() {
        let mut left = pairs[pair].0;
        while left > 0 {
            out[at] = pairs[pair].1;
            at += 1;
            left -= 1;
        }
        pair += 1;
    }
    assert!(at == SIZE);
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Other,
    /// Chinese signs, Japanese or Korean ones: they get cut into pairs.
    Pairs,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Token {
    pub text: Vec<u16>,
    pub start: usize,
    pub end: usize,
    /// How many places after the word before it. More than 1 when words were left out.
    pub step: u32,
    pub kind: Kind,
}

fn class(code: u32) -> usize {
    let block = usize::from(TOP[(code >> 8) as usize]) << 8;
    usize::from(BLOCKS[block | (code & 0xFF) as usize])
}

/// The end of what begins at `start`, and what it is.
fn next(text: &[u16], start: usize) -> (usize, u8) {
    let mut end = text.len().min(start + LONGEST);
    if end == start + LONGEST && (0xD800..0xDC00).contains(&text[end - 1]) {
        end -= 1;
    }
    let (mut state, mut at) = (0, start);
    let mut found = (start, 1);
    while at < end {
        let (code, size) = letters::at(&text[..end], at);
        at += size;
        let Ok(next) = usize::try_from(GO[usize::from(ROW[state]) + class(code)]) else {
            break;
        };
        state = next;
        if STATE[state] & 1 != 0 {
            found = (at, ACTION[state]);
            if STATE[state] & 8 != 0 {
                break;
            }
        }
    }
    found
}

pub fn tokens(text: &[u16]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let (end, action) = next(text, start);
        // Every sign alone is something, so this never stands still. If it did, one step is better than forever.
        let end = end.max(start + 1);
        if action != 1 {
            out.push(Token {
                text: text[start..end].to_vec(),
                start,
                end,
                step: 1,
                // 6 Korean, 7 Chinese signs, 8 and 9 the two Japanese alphabets.
                kind: if (6..=9).contains(&action) {
                    Kind::Pairs
                } else {
                    Kind::Other
                },
            });
        }
        start = end;
    }
    out
}
