//! What Java 25 knows about letters: `Character.isLetter`, `isDigit`, `getNumericValue`, `getType` and `toLowerCase`.
#[rustfmt::skip]
mod tables;
use std::cmp::Ordering;
use tables::{LETTERS, LOWER, MARKS, ZEROS};

fn within(ranges: &[(u32, u32)], code: u32) -> bool {
    let found = ranges.binary_search_by(|&(first, last)| match () {
        () if last < code => Ordering::Less,
        () if first > code => Ordering::Greater,
        () => Ordering::Equal,
    });
    found.is_ok()
}

pub fn letter(code: u32) -> bool {
    within(LETTERS, code)
}

/// A sign that sits on the letter before it: `Character.NON_SPACING_MARK`.
pub fn mark(code: u32) -> bool {
    within(MARKS, code)
}

pub fn digit(code: u32) -> Option<u16> {
    let at = ZEROS.partition_point(|&zero| zero <= code);
    let value = code - ZEROS.get(at.checked_sub(1)?)?;
    (value < 10).then_some(value as u16)
}

pub fn lower(code: u32) -> u32 {
    if code < 0x80 {
        return if (0x41..=0x5A).contains(&code) {
            code + 0x20
        } else {
            code
        };
    }
    let at = LOWER.partition_point(|&(first, ..)| first <= code);
    // Rows can lie in one another, never more than two.
    for &(first, last, step, way) in LOWER[..at].iter().rev().take(2) {
        if code <= last && (code - first).is_multiple_of(step) {
            return code.wrapping_add_signed(way);
        }
    }
    code
}

/// The letter at a place of a text, and how many numbers it takes. `Character.codePointAt`.
pub fn at(text: &[u16], place: usize) -> (u32, usize) {
    let first = text[place];
    if let (0xD800..=0xDBFF, Some(&second @ 0xDC00..=0xDFFF)) = (first, text.get(place + 1)) {
        let code = 0x10000 + ((u32::from(first) - 0xD800) << 10) + (u32::from(second) - 0xDC00);
        return (code, 2);
    }
    (u32::from(first), 1)
}

/// `Character.toChars`, over what is there. The small letter of a letter always takes the same room.
pub fn put(text: &mut [u16], place: usize, code: u32) {
    if code < 0x10000 {
        text[place] = code as u16;
    } else {
        text[place] = (0xD800 + ((code - 0x10000) >> 10)) as u16;
        text[place + 1] = (0xDC00 + ((code - 0x10000) & 0x3FF)) as u16;
    }
}

/// Every letter of a text changed by itself.
pub fn each(text: &mut [u16], change: impl Fn(u32) -> u32) {
    let mut place = 0;
    while place < text.len() {
        let (code, size) = at(text, place);
        put(text, place, change(code));
        place += size;
    }
}
