//! The words that a search leaves out in each language, and the English words that Lucene knows.
#[rustfmt::skip]
mod english;
#[rustfmt::skip]
pub mod lists;
use std::collections::{HashMap, HashSet};

pub type Set = HashSet<Vec<u16>>;

pub fn set(words: &str) -> Set {
    words
        .split(' ')
        .map(|word| word.encode_utf16().collect())
        .collect()
}

/// What to do with an English word that is in the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Known {
    Stays,
    /// It stays too, but some steps go on looking.
    Exception,
    Becomes(&'static str),
}

pub fn english() -> HashMap<&'static [u8], Known> {
    let row = |row: &'static str| match row.split_once('=') {
        Some((word, becomes)) => (word.as_bytes(), Known::Becomes(becomes)),
        None => match row.strip_suffix('!') {
            Some(word) => (word.as_bytes(), Known::Exception),
            None => (row.as_bytes(), Known::Stays),
        },
    };
    english::KNOWN.split(' ').map(row).collect()
}
