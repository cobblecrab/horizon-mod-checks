//! What was typed, taken apart: `QueryStringSplitter`, `GuideQueryParser`, and how Lucene tidies such a question up.
use super::analysis::{Analyzer, Language};
use super::letters;

type Word = Vec<u16>;

/// `Character.isWhitespace` for one `char`. Spaces that keep words together don't count.
fn space(letter: char) -> bool {
    letter.is_whitespace() && !matches!(letter, '\u{85}' | '\u{A0}' | '\u{2007}' | '\u{202F}')
        || ('\u{1C}'..='\u{1F}').contains(&letter)
}

/// `QueryStringSplitter.split`: words, and what stands between quotes.
pub fn split(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut quoted = false;
    for letter in text.chars() {
        if matches!(letter, '"' | '\'') {
            if quoted {
                parts.push(std::mem::take(&mut part));
            }
            quoted = !quoted;
        } else if !quoted && space(letter) {
            if !part.is_empty() {
                parts.push(std::mem::take(&mut part));
            }
        } else {
            part.push(letter);
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// The two texts of a page.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Field {
    Title,
    Text,
}

/// A word with stars: `*` is anything, `?` is one letter.
#[derive(Clone, PartialEq, Debug)]
pub struct Pattern {
    /// The letters it has to begin with.
    pub start: Word,
    parts: Vec<Part>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Letter(u32),
    One,
    Any,
}

impl Pattern {
    fn new(text: &[u16]) -> Pattern {
        let mut parts = Vec::new();
        let mut at = 0;
        while at < text.len() {
            let (code, size) = letters::at(text, at);
            at += size;
            parts.push(match code {
                0x2A => Part::Any,
                0x3F => Part::One,
                0x5C if at < text.len() => {
                    let (code, size) = letters::at(text, at);
                    at += size;
                    Part::Letter(code)
                }
                _ => Part::Letter(code),
            });
        }
        let mut start = Vec::new();
        for part in &parts {
            let Part::Letter(code) = part else { break };
            let size = start.len();
            start.resize(size + if *code < 0x10000 { 1 } else { 2 }, 0);
            letters::put(&mut start, size, *code);
        }
        Pattern { start, parts }
    }

    pub fn fits(&self, word: &[u16]) -> bool {
        // Where it goes on when it doesn't fit: the last star, with one letter more for it.
        let mut again = None;
        let (mut at, mut part) = (0, 0);
        loop {
            if self.parts.get(part) == Some(&Part::Any) {
                part += 1;
                again = Some((at, part));
                continue;
            }
            if at == word.len() {
                if part == self.parts.len() {
                    return true;
                }
            } else {
                let (code, size) = letters::at(word, at);
                let fits = match self.parts.get(part) {
                    Some(Part::Letter(letter)) => *letter == code,
                    Some(_) => true,
                    None => false,
                };
                if fits {
                    at += size;
                    part += 1;
                    continue;
                }
            }
            let Some((from, after)) = again else {
                return false;
            };
            if from >= word.len() {
                return false;
            }
            let from = from + letters::at(word, from).1;
            again = Some((from, after));
            (at, part) = (from, after);
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Word(Word),
    /// Words that follow each other, each with its place.
    Phrase(Vec<(Word, u32)>),
    Pattern(Pattern),
    /// Any of these, each worth so much.
    Any(Vec<(Ask, f32)>),
}

/// One question to one text of the pages of one language.
#[derive(Clone, PartialEq, Debug)]
pub struct Clause {
    pub language: Language,
    pub field: Field,
    pub ask: Ask,
    pub worth: f32,
}

/// `createPhraseQuery` and `createBooleanQuery`. `None` when nothing is left of it.
fn words(analyzer: &Analyzer, text: &str, phrase: bool) -> Option<Ask> {
    let mut found = analyzer.words(&text.encode_utf16().collect::<Word>());
    if found.len() < 2 {
        return found.pop().map(|word| Ask::Word(word.text));
    }
    let mut place = 0;
    Some(if phrase {
        let placed = |word: super::tokenizer::Token| {
            place += word.step;
            (word.text, place)
        };
        Ask::Phrase(found.into_iter().map(placed).collect())
    } else {
        let one = |word: super::tokenizer::Token| (Ask::Word(word.text), 1.0);
        Ask::Any(found.into_iter().map(one).collect())
    })
}

/// `GuideQueryParser.parse`, as it was asked. Words that every page has, such as "the", are left out. In the original one of
/// them stops the whole search (B113).
pub fn parse<'a>(text: &str, languages: impl Iterator<Item = &'a Analyzer>) -> Vec<Clause> {
    let parts = split(text);
    let mut clauses = Vec::new();
    for analyzer in languages {
        for (field, open, worth) in [
            (Field::Title, false, 1.2),
            (Field::Text, false, 1.0),
            (Field::Title, true, 0.4),
            (Field::Text, true, 0.2),
        ] {
            let mut any = Vec::with_capacity(parts.len());
            for (at, part) in parts.iter().enumerate() {
                let ask = if part.contains(' ') {
                    words(analyzer, part, true)
                } else {
                    let last = open && at + 1 == parts.len() && !part.ends_with('*');
                    let part = if last {
                        format!("{part}*")
                    } else {
                        part.clone()
                    };
                    if part.contains('*') {
                        Some(Ask::Pattern(Pattern::new(&analyzer.even(&part))))
                    } else {
                        words(analyzer, &part, false)
                    }
                };
                any.extend(ask.map(|ask| (ask, 1.0)));
            }
            clauses.push(Clause {
                language: analyzer.language(),
                field,
                ask: Ask::Any(any),
                worth,
            });
        }
    }
    clauses
}

/// Whether the original finds nothing because of such a word.
#[cfg(test)]
pub fn stops_java(text: &str, analyzer: &Analyzer) -> bool {
    let left = |part: &String| part.contains('*') || words(analyzer, part, false).is_some();
    !split(text).iter().all(left)
}

/// Puts a question together with the same one that is there already.
fn add(all: &mut Vec<(Ask, f64)>, ask: Ask, worth: f64) {
    match all.iter_mut().find(|(other, _)| *other == ask) {
        Some((_, before)) => *before += worth,
        None => all.push((ask, worth)),
    }
}

/// `BooleanQuery.rewrite`: questions in questions become one list, and what is asked twice counts double.
fn tidy(ask: Ask) -> (Ask, f32) {
    let Ask::Any(asks) = ask else {
        return (ask, 1.0);
    };
    let mut all = Vec::new();
    for (ask, worth) in asks {
        match tidy(ask) {
            (Ask::Any(inner), 1.0) if worth == 1.0 => {
                for (ask, worth) in inner {
                    add(&mut all, ask, worth.into());
                }
            }
            (ask, own) => add(&mut all, ask, f64::from(own) * f64::from(worth)),
        }
    }
    if all.len() == 1 {
        let (ask, worth) = all.remove(0);
        return (ask, worth as f32);
    }
    let single = |(ask, worth)| (ask, worth as f32);
    (Ask::Any(all.into_iter().map(single).collect()), 1.0)
}

/// The same for the questions to different texts. The same question twice is put together before one is taken apart.
pub fn tidied(clauses: Vec<Clause>) -> Vec<Clause> {
    let own = |clause: Clause| {
        let (ask, own) = tidy(clause.ask);
        let worth = f64::from(own) * f64::from(clause.worth);
        (Clause { ask, ..clause }, worth)
    };
    let whole = together(clauses.into_iter().map(own));
    let mut parts = Vec::new();
    for (clause, worth) in whole {
        match clause.ask {
            Ask::Any(asks) if worth as f32 == 1.0 => {
                let part = |(ask, worth): (Ask, f32)| (Clause { ask, ..clause }, worth.into());
                parts.extend(asks.into_iter().map(part));
            }
            ask => parts.push((Clause { ask, ..clause }, worth)),
        }
    }
    let done = |(clause, worth): (Clause, f64)| Clause {
        worth: worth as f32,
        ..clause
    };
    together(parts.into_iter()).into_iter().map(done).collect()
}

fn together(clauses: impl Iterator<Item = (Clause, f64)>) -> Vec<(Clause, f64)> {
    let mut out: Vec<(Clause, f64)> = Vec::new();
    for (clause, worth) in clauses {
        let same = |(other, _): &&mut (Clause, f64)| {
            other.language == clause.language
                && other.field == clause.field
                && other.ask == clause.ask
        };
        match out.iter_mut().find(same) {
            Some((_, before)) => *before += worth,
            None => out.push((clause, worth)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `QueryStringSplitterTest`.
    #[test]
    fn quotes_keep_words_together() {
        for (text, parts) in [
            (
                "apple \"orange juice\" banana \"grape fruit\"",
                "apple|orange juice|banana|grape fruit",
            ),
            ("apple orange banana", "apple|orange|banana"),
            ("\"quoted term\"", "quoted term"),
            ("'quoted term'", "quoted term"),
            ("term with spaces", "term|with|spaces"),
            ("  apple  banana  ", "apple|banana"),
            ("\"apple banana\" orange", "apple banana|orange"),
            ("apple", "apple"),
            ("apple   orange    banana", "apple|orange|banana"),
            ("   \"apple pie\"   banana   ", "apple pie|banana"),
        ] {
            assert_eq!(split(text), parts.split('|').collect::<Vec<_>>());
        }
        assert!(split("").is_empty());
    }

    #[test]
    fn stars_stand_for_anything() {
        let fits = |pattern: &str, word: &str| {
            let units = |text: &str| text.encode_utf16().collect::<Word>();
            Pattern::new(&units(pattern)).fits(&units(word))
        };
        assert!(fits("che*", "chest") && fits("che*", "che") && !fits("che*", "ache"));
        assert!(fits("*e*t", "chest") && fits("*", "") && fits("a?c*", "a👍c"));
        assert!(!fits("a?", "a") && fits("a\\*", "a*") && !fits("a\\*", "ab"));
        assert!(fits("*ab*ab", "abxabab") && !fits("*ab*ab", "ab"));
    }
}
