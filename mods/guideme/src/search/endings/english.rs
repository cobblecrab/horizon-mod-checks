//! `KStemmer`: looks an English word up in a list, and takes endings off until it finds one that is in there.
use crate::search::words::{self, Known};
use std::collections::HashMap;
use std::sync::LazyLock;

static WORDS: LazyLock<HashMap<&'static [u8], Known>> = LazyLock::new(words::english);

/// Java's builder: what was cut off stays readable behind the end.
#[derive(Default)]
pub struct Builder {
    text: Vec<u8>,
    size: usize,
}

impl Builder {
    pub fn char_at(&self, at: i32) -> u16 {
        u16::from(self.text[at as usize])
    }

    pub fn set_char_at(&mut self, at: i32, unit: u16) {
        self.text[at as usize] = unit as u8;
    }

    pub fn set_length(&mut self, size: i32) {
        self.size = size as usize;
    }

    pub fn length(&self) -> i32 {
        self.size as i32
    }

    pub fn unsafe_write(&mut self, unit: u16) {
        self.text[self.size] = unit as u8;
        self.size += 1;
    }

    pub fn append(&mut self, part: &[u16]) {
        for &unit in part {
            self.unsafe_write(unit);
        }
    }

    fn now(&self) -> &[u8] {
        &self.text[..self.size]
    }
}

#[derive(Default)]
pub struct English {
    pub word: Builder,
    pub k: i32,
    pub j: i32,
    found: Option<Known>,
}

impl English {
    pub fn ends_in(&mut self, ending: &[u16]) -> bool {
        let long = ending.len() as i32;
        if long > self.k {
            return false;
        }
        let from = self.word.length() - long;
        let same = |(at, &unit): (i32, &u16)| self.word.char_at(from + at) == unit;
        if long > 4 {
            // Java's own loop moves its mark before it knows the answer.
            self.j = self.k;
        }
        let found = (0..).zip(ending).all(same);
        if found {
            self.j = from - 1;
        }
        found
    }

    pub fn lookup(&mut self) -> bool {
        self.found = WORDS.get(self.word.now()).copied();
        self.found.is_some()
    }

    /// Whether the word is in the list and isn't an exception. Then it counts as found.
    pub fn known_well(&mut self) -> bool {
        if self.found.is_none() {
            let entry = WORDS.get(self.word.now()).copied();
            self.found = entry.filter(|&entry| entry != Known::Exception);
        }
        self.found.is_some_and(|entry| entry != Known::Exception)
    }

    pub fn set_suffix(&mut self, ending: &[u16]) {
        self.word.set_length(self.j + 1);
        self.word.append(ending);
        self.k = self.j + ending.len() as i32;
    }
}

type Step = fn(&mut English);

const STEPS: [Step; 17] = [
    English::plural,
    English::past_tense,
    English::aspect,
    English::ity_endings,
    English::ness_endings,
    English::ion_endings,
    English::er_and_or_endings,
    English::ly_endings,
    English::al_endings,
    |word| {
        word.known_well();
        word.ive_endings();
    },
    English::ize_endings,
    English::ment_endings,
    English::ble_endings,
    English::ism_endings,
    English::ic_endings,
    English::ncy_endings,
    English::nce_endings,
];

/// The word without its ending, or `None` when it stays as it was.
pub fn stem(term: &[u16]) -> Option<Vec<u16>> {
    if !(3..50).contains(&term.len()) {
        return None;
    }
    let small = term.iter().all(|unit| (0x61..=0x7A).contains(unit));
    let text = term.iter().map(|&unit| unit as u8);
    let mut text: Vec<u8> = if term.iter().all(|&unit| unit < 0x80) {
        text.collect()
    } else {
        return None;
    };
    let units = |word: &[u8]| word.iter().map(|&unit| u16::from(unit)).collect();
    match WORDS.get(text.as_slice()) {
        Some(Known::Becomes(word)) => return Some(units(word.as_bytes())),
        Some(_) => return None,
        None if !small => return None,
        None => {}
    }
    let size = text.len();
    text.resize(size + 10, 0);
    let mut word = English {
        word: Builder { text, size },
        k: size as i32 - 1,
        ..English::default()
    };
    for step in STEPS {
        step(&mut word);
        if word.found.is_some() {
            break;
        }
    }
    if let Some(Known::Becomes(root)) = word.found {
        return Some(units(root.as_bytes()));
    }
    Some(units(word.word.now()))
}
