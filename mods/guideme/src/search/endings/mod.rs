//! Taking the ending off a word, for the languages where Lucene has a small program of its own for it. The files that say "Made by"
//! come from `tools/guideme/search/endings.py`, which turns Lucene's Java into them. Here is what they share.
use super::letters;
use std::ops::{Index, IndexMut};

macro_rules! made {
    ($($name:ident),*) => {
        $(
            #[rustfmt::skip]
            #[allow(clippy::all, clippy::pedantic, unused_mut, unused_imports, unused_parens, dead_code, reason = "a machine wrote it")]
            pub mod $name;
        )*
    };
}
made!(
    arabic,
    brazilian,
    bulgarian,
    czech,
    english_endings,
    french,
    german,
    greek,
    hindi,
    indic_table,
    italian,
    persian,
    portuguese,
    romanian,
    spanish
);
pub mod brazilian_steps;
pub mod english;
pub mod german_letters;
pub mod indic;

/// A word with room behind it. The programs keep its length apart and look at places that they count themselves.
pub struct Text(Vec<u16>);

impl Index<i32> for Text {
    type Output = u16;

    fn index(&self, at: i32) -> &u16 {
        &self.0[at as usize]
    }
}

impl IndexMut<i32> for Text {
    fn index_mut(&mut self, at: i32) -> &mut u16 {
        &mut self.0[at as usize]
    }
}

/// Lets one of the programs change a word.
pub fn change(word: &mut Vec<u16>, program: fn(&mut Text, i32) -> i32) {
    let mut text = Text(std::mem::take(word));
    let size = text.0.len() as i32;
    let size = program(&mut text, size);
    *word = text.0;
    word.truncate(size as usize);
}

fn letter(unit: u16) -> bool {
    letters::letter(unit.into())
}

fn ends_with(s: &Text, len: i32, ending: &[u16]) -> bool {
    s.0[..len as usize].ends_with(ending)
}

fn contains(words: &[&[u16]], s: &Text, len: i32) -> bool {
    words.contains(&&s.0[..len as usize])
}

fn starts_with_check_length(s: &Text, len: i32, beginning: &[u16]) -> bool {
    let shortest = if beginning.len() == 1 {
        4
    } else {
        beginning.len() + 2
    };
    len as usize >= shortest && s.0.starts_with(beginning)
}

fn ends_with_check_length(s: &Text, len: i32, ending: &[u16]) -> bool {
    len as usize >= ending.len() + 2 && ends_with(s, len, ending)
}

fn delete(s: &mut Text, at: i32, len: i32) -> i32 {
    delete_n(s, at, len, 1)
}

fn delete_n(s: &mut Text, at: i32, len: i32, count: i32) -> i32 {
    s.0.copy_within((at + count) as usize..len as usize, at as usize);
    len - count
}
