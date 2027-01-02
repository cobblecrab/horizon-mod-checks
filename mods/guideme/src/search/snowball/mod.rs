//! What the word-ending programs of Snowball run on: `SnowballProgram` and `Among` of Lucene 10.3.2. The programs themselves are
//! made by `tools/guideme/search/snowball.py`.
use std::cmp::Ordering;

#[rustfmt::skip]
macro_rules! languages {
    ($($file:ident $name:ident),*) => {
        $(
            #[allow(clippy::all, clippy::pedantic, unused_labels, unused_assignments, unused_mut, reason = "a machine wrote it")]
            mod $file;
            pub use $file::$name;
        )*
    };
}

languages!(
    catalan Catalan, danish Danish, dutch Dutch, finnish Finnish, hungarian Hungarian, irish Irish, norwegian Norwegian,
    romanian Romanian, russian Russian, swedish Swedish, turkish Turkish
);

pub trait Program: Default {
    fn word(&mut self) -> &mut Word;
    fn run(&mut self) -> bool;
}

/// `SnowballFilter`: the word without its ending.
pub fn stem<P: Program>(text: &mut Vec<u16>) {
    let mut program = P::default();
    program.word().begin(std::mem::take(text));
    program.run();
    *text = std::mem::take(&mut program.word().text);
}

/// The word, and the places in it that the programs work with.
#[derive(Default)]
pub struct Word {
    text: Vec<u16>,
    cursor: i32,
    limit: i32,
    limit_backward: i32,
    bra: i32,
    ket: i32,
}

/// An ending, the row of the longest ending that this one ends with, what it is good for, and a question to ask first.
struct Among<P: 'static>(&'static [u16], i32, i32, Option<fn(&mut P) -> bool>);

fn within(set: &[u8], unit: u16, low: i32, high: i32) -> bool {
    let unit = i32::from(unit);
    if unit > high || unit < low {
        return false;
    }
    let place = (unit - low) as usize;
    set[place >> 3] & (1 << (place & 7)) != 0
}

impl Word {
    fn begin(&mut self, text: Vec<u16>) {
        self.limit = text.len() as i32;
        self.ket = self.limit;
        self.text = text;
    }

    fn ahead(&self) -> Option<u16> {
        (self.cursor < self.limit).then(|| self.text[self.cursor as usize])
    }

    fn behind(&self) -> Option<u16> {
        (self.cursor > self.limit_backward).then(|| self.text[self.cursor as usize - 1])
    }

    fn in_grouping(&mut self, set: &[u8], low: i32, high: i32) -> bool {
        let found = self
            .ahead()
            .is_some_and(|unit| within(set, unit, low, high));
        self.cursor += i32::from(found);
        found
    }

    fn in_grouping_b(&mut self, set: &[u8], low: i32, high: i32) -> bool {
        let found = self
            .behind()
            .is_some_and(|unit| within(set, unit, low, high));
        self.cursor -= i32::from(found);
        found
    }

    fn out_grouping(&mut self, set: &[u8], low: i32, high: i32) -> bool {
        let found = self
            .ahead()
            .is_some_and(|unit| !within(set, unit, low, high));
        self.cursor += i32::from(found);
        found
    }

    fn out_grouping_b(&mut self, set: &[u8], low: i32, high: i32) -> bool {
        let found = self
            .behind()
            .is_some_and(|unit| !within(set, unit, low, high));
        self.cursor -= i32::from(found);
        found
    }

    fn eq_s(&mut self, part: &[u16]) -> bool {
        let ahead = self.text.get(self.cursor as usize..self.limit as usize);
        let found = ahead.is_some_and(|ahead| ahead.starts_with(part));
        if found {
            self.cursor += part.len() as i32;
        }
        found
    }

    fn eq_s_b(&mut self, part: &[u16]) -> bool {
        let behind = self
            .text
            .get(self.limit_backward as usize..self.cursor as usize);
        let found = behind.is_some_and(|behind| behind.ends_with(part));
        if found {
            self.cursor -= part.len() as i32;
        }
        found
    }

    fn slice(&self) -> Vec<u16> {
        self.text[self.bra as usize..self.ket as usize].to_vec()
    }

    fn slice_from(&mut self, part: &[u16]) {
        let (bra, ket) = (self.bra, self.ket);
        self.text
            .splice(bra as usize..ket as usize, part.iter().copied());
        let longer = part.len() as i32 - (ket - bra);
        self.limit += longer;
        if self.cursor >= ket {
            self.cursor += longer;
        } else if self.cursor > bra {
            self.cursor = bra;
        }
    }
}

/// How the word goes on after `cursor`, against an ending. The second is how much is the same.
fn forward(word: &Word, ending: &[u16], from: usize) -> (Ordering, usize) {
    let mut same = from;
    while same < ending.len() {
        let at = word.cursor + same as i32;
        if at == word.limit {
            return (Ordering::Less, same);
        }
        match word.text[at as usize].cmp(&ending[same]) {
            Ordering::Equal => same += 1,
            other => return (other, same),
        }
    }
    (Ordering::Equal, same)
}

fn backward(word: &Word, ending: &[u16], from: usize) -> (Ordering, usize) {
    let mut same = from;
    while same < ending.len() {
        let at = word.cursor - same as i32;
        if at == word.limit_backward {
            return (Ordering::Less, same);
        }
        match word.text[at as usize - 1].cmp(&ending[ending.len() - 1 - same]) {
            Ordering::Equal => same += 1,
            other => return (other, same),
        }
    }
    (Ordering::Equal, same)
}

type Compare = fn(&Word, &[u16], usize) -> (Ordering, usize);

fn among<P: Program>(program: &mut P, rows: &[Among<P>], compare: Compare, way: i32) -> i32 {
    let (mut low, mut high) = (0, rows.len());
    let (mut low_same, mut high_same) = (0, 0);
    let mut looked_at_first = false;
    loop {
        let middle = low + ((high - low) >> 1);
        let (order, same) = compare(program.word(), rows[middle].0, low_same.min(high_same));
        if order == Ordering::Less {
            (high, high_same) = (middle, same);
        } else {
            (low, low_same) = (middle, same);
        }
        if high - low <= 1 {
            if low > 0 || high == low || looked_at_first {
                break;
            }
            looked_at_first = true;
        }
    }
    let from = program.word().cursor;
    let mut row = low as i32;
    while row >= 0 {
        let Among(ending, shorter, result, question) = &rows[row as usize];
        if low_same >= ending.len() {
            let after = from + way * ending.len() as i32;
            program.word().cursor = after;
            let Some(question) = question else {
                return *result;
            };
            let yes = question(program);
            program.word().cursor = after;
            if yes {
                return *result;
            }
        }
        row = *shorter;
    }
    0
}

fn find_among<P: Program>(program: &mut P, rows: &[Among<P>]) -> i32 {
    among(program, rows, forward, 1)
}

fn find_among_b<P: Program>(program: &mut P, rows: &[Among<P>]) -> i32 {
    among(program, rows, backward, -1)
}
