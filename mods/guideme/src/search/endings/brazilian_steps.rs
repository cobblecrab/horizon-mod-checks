//! `BrazilianStemmer`, around the lists that `brazilian.rs` has.
use super::brazilian::{FIRST, SECOND};
use crate::search::letters::letter;

/// Which part of the word has to have the ending.
#[derive(Clone, Copy)]
pub enum Region {
    R1,
    R2,
    Rv,
}

/// How long it has to be, the ending, where it has to be, what has to come before it, and what it becomes. `None` leaves the word
/// as it is, but the step still counts as done.
pub struct Row(
    pub usize,
    pub &'static str,
    pub Region,
    pub &'static str,
    pub Option<&'static str>,
);

fn vowel(letter: char) -> bool {
    matches!(letter, 'a' | 'e' | 'i' | 'o' | 'u')
}

/// What comes after the first vowel and the letter after it.
fn after_vowel(word: &[char]) -> Option<&[char]> {
    let last = word.len().checked_sub(1)?;
    let first = word[..last].iter().position(|&letter| vowel(letter))?;
    let after = word[first..last]
        .iter()
        .position(|&letter| !vowel(letter))?;
    Some(&word[first + after + 1..])
}

fn rest(word: &[char]) -> Option<&[char]> {
    let last = word.len() - 1;
    let from = |wanted: bool| {
        let inside = word.get(2..last).unwrap_or_default();
        inside.iter().position(|&letter| vowel(letter) == wanted)
    };
    if last > 0
        && !vowel(word[1])
        && let Some(at) = from(true)
    {
        return Some(&word[at + 3..]);
    }
    if last > 1
        && vowel(word[0])
        && vowel(word[1])
        && let Some(at) = from(false)
    {
        return Some(&word[at + 3..]);
    }
    (last > 2).then(|| &word[3..])
}

fn plain(letter: char) -> char {
    match letter {
        'á' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// The word without its ending, or `None` when it stays as it was. The word is in small letters already.
pub fn stem(term: &[u16]) -> Option<String> {
    // Letters that take two numbers count as no letter, so such a word only loses its accents.
    let units = term.len();
    let word: Vec<char> = char::decode_utf16(term.iter().copied())
        .map(|letter| plain(letter.unwrap_or(char::REPLACEMENT_CHARACTER)))
        .collect();
    // Java cuts quotes and points off here too, but a word never begins or ends with one.
    if !(3..30).contains(&units) {
        return None;
    }
    let mut word_now: String = word.iter().collect();
    if term.iter().any(|&unit| !letter(unit.into())) {
        return Some(word_now);
    }
    let text = |part: Option<&[char]>| part.map(|part| part.iter().collect::<String>());
    let r1 = after_vowel(&word);
    let r2 = text(r1.and_then(after_vowel));
    let (r1, rv) = (text(r1), text(rest(&word)));
    let ends = |region: &Option<String>, ending: &str| {
        region
            .as_ref()
            .is_some_and(|region| region.ends_with(ending))
    };
    let found = |row: &&Row, long: usize| {
        let region = match row.2 {
            Region::R1 => &r1,
            Region::R2 => &r2,
            Region::Rv => &rv,
        };
        long >= row.0 && ends(region, row.1)
    };
    let step = FIRST
        .iter()
        .find(|row| {
            found(row, word.len())
                && word_now
                    .strip_suffix(row.1)
                    .is_some_and(|before| before.ends_with(row.3))
        })
        .or_else(|| {
            let long = rv.as_ref()?.chars().count();
            SECOND.iter().find(|row| found(row, long))
        });
    let cut = |word: &mut String, ending: &str| {
        if word.ends_with(ending) {
            word.truncate(word.len() - ending.len());
        }
    };
    if let Some(row) = step {
        if let Some(becomes) = row.4 {
            cut(&mut word_now, row.1);
            word_now.push_str(becomes);
        }
        if ends(&rv, "ci") {
            cut(&mut word_now, "i");
        }
    } else if let Some(ending) = ["os", "a", "i", "o"]
        .iter()
        .find(|ending| ends(&rv, ending))
    {
        cut(&mut word_now, ending);
    }
    if ends(&rv, "e") {
        cut(&mut word_now, "e");
        if ends(&rv, "gue") {
            cut(&mut word_now, "u");
        } else if ends(&rv, "cie") {
            cut(&mut word_now, "i");
        }
    }
    Some(word_now)
}
