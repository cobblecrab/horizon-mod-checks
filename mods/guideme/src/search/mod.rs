//! Looking something up in a guide. `guideme.internal.search`, and what it uses of Lucene 10.3.2.

/// A text as the numbers of Java's `char`s, worked out while this is built.
macro_rules! units {
    ($text:literal) => {{
        const SIZE: usize = $crate::search::units::size($text);
        const UNITS: [u16; SIZE] = $crate::search::units::of($text);
        &UNITS as &[u16]
    }};
}

mod analysis;
mod endings;
mod highlight;
pub mod index;
mod letters;
mod page;
mod query;
mod snowball;
mod tokenizer;
pub mod units;
mod words;
