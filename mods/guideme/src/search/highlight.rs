//! The piece of a page that is shown under its title, with the found words marked: Lucene's `Highlighter` and `QueryScorer`.
use super::query::{Ask, Clause};
use super::tokenizer::Token;
use std::collections::{HashMap, HashSet};

/// How much of a page it looks at.
const MOST: usize = 50 * 1024;
/// About how long a piece is.
const PIECE: usize = 100;

/// `WeightedSpanTerm`: how much a word counts, and for the words of a phrase where they have to stand.
#[derive(Debug)]
struct Weight {
    worth: f32,
    only: Option<Vec<(u32, u32)>>,
}

struct Weights<'a> {
    /// Every word of the page, and where it stands.
    places: HashMap<&'a [u16], Vec<u32>>,
    found: HashMap<Vec<u16>, Weight>,
}

impl Weights<'_> {
    fn word(&mut self, word: &[u16], worth: f32) {
        self.found
            .insert(word.to_vec(), Weight { worth, only: None });
    }

    fn ask(&mut self, ask: &Ask, worth: f32) {
        match ask {
            Ask::Word(word) => self.word(word, worth),
            Ask::Phrase(words) => self.phrase(words, worth),
            Ask::Any(asks) => {
                for (ask, more) in asks {
                    self.ask(ask, worth * more);
                }
            }
            Ask::Pattern(pattern) => {
                let fits = self.places.keys().filter(|word| pattern.fits(word));
                for word in fits.map(|word| word.to_vec()).collect::<Vec<_>>() {
                    self.word(&word, worth);
                }
            }
        }
    }

    /// `SpanNearQuery` in order. The words may stand further apart by as many places as were left out between them.
    fn phrase(&mut self, words: &[(Vec<u16>, u32)], worth: f32) {
        let (Some(first), Some(last)) = (words.first(), words.last()) else {
            return;
        };
        let room = (last.1 - first.1 + 1).saturating_sub(words.len() as u32);
        let rows: Option<Vec<&Vec<u32>>> = words
            .iter()
            .map(|(word, _)| self.places.get(word.as_slice()))
            .collect();
        let Some(rows) = rows else { return };
        let mut spans = Vec::new();
        'starts: for &start in rows[0] {
            let mut end = start + 1;
            for row in &rows[1..] {
                let Some(next) = row.get(row.partition_point(|&place| place < end)) else {
                    break 'starts;
                };
                end = next + 1;
            }
            if end - start - rows.len() as u32 <= room {
                spans.push((start, end - 1));
            }
        }
        if spans.is_empty() {
            return;
        }
        for (word, _) in words {
            let weight = self.found.entry(word.clone()).or_insert(Weight {
                worth,
                only: Some(Vec::new()),
            });
            if let Some(only) = &mut weight.only {
                only.extend(&spans);
            }
        }
    }

    fn worth(&self, word: &[u16], place: u32) -> f32 {
        let fits = |weight: &&Weight| match &weight.only {
            None => true,
            Some(spans) => spans
                .iter()
                .any(|&(start, end)| (start..=end).contains(&place)),
        };
        self.found
            .get(word)
            .filter(fits)
            .map_or(0.0, |weight| weight.worth)
    }
}

/// `TokenGroup`: words that lie over one another, and the part of them that was found.
#[derive(Default)]
struct Group {
    count: usize,
    end: usize,
    from: usize,
    to: usize,
    worth: f32,
}

impl Group {
    fn add(&mut self, token: &Token, worth: f32) {
        if self.count >= 50 {
            return;
        }
        if self.count == 0 {
            (self.from, self.to, self.end) = (token.start, token.end, token.end);
            self.worth += worth;
        } else {
            self.end = self.end.max(token.end);
            if worth > 0.0 {
                if self.worth == 0.0 {
                    (self.from, self.to) = (token.start, token.end);
                } else {
                    self.from = self.from.min(token.start);
                    self.to = self.to.max(token.end);
                }
                self.worth += worth;
            }
        }
        self.count += 1;
    }
}

/// The best piece of a page, with `<B>` and `</B>` around what was found. Empty when none of the words is in there.
pub fn best(clauses: &[Clause], guide: &str, text: &[u16], tokens: Vec<Token>) -> Vec<u16> {
    let mut seen = 0;
    let tokens: Vec<(Token, u32)> = tokens
        .into_iter()
        .take_while(|token| {
            let go_on = seen < MOST;
            seen += token.end - token.start;
            go_on
        })
        .scan(0, |place, token| {
            *place += token.step;
            Some((token, *place - 1))
        })
        .collect();
    let mut weights = Weights {
        places: HashMap::new(),
        found: HashMap::new(),
    };
    for (token, place) in &tokens {
        weights.places.entry(&token.text).or_default().push(*place);
    }
    for clause in clauses {
        weights.ask(&clause.ask, clause.worth);
    }
    // That it has to be this guide is a part of the question too, so its name counts when a page mentions it.
    weights.word(&guide.encode_utf16().collect::<Vec<_>>(), 1.0);

    let mut out = Vec::new();
    // Where each piece begins, and what it is worth.
    let mut pieces = vec![(0, 0.0)];
    let mut piece_words: HashSet<&[u16]> = HashSet::new();
    let mut worth_now = 0.0;
    let mut group = Group::default();
    let mut last = 0;
    let flush = |group: &Group, out: &mut Vec<u16>, last: &mut usize| {
        if group.from > *last {
            out.extend(&text[*last..group.from]);
        }
        let marks = group.worth > 0.0;
        if marks {
            out.extend(units!("<B>"));
        }
        out.extend(&text[group.from..group.to]);
        if marks {
            out.extend(units!("</B>"));
        }
        *last = group.to.max(*last);
    };
    for (token, place) in &tokens {
        if token.start >= MOST {
            break;
        }
        if group.count > 0 && token.start >= group.end {
            flush(&group, &mut out, &mut last);
            group = Group::default();
            if token.end >= PIECE * pieces.len() {
                if let Some(piece) = pieces.last_mut() {
                    piece.1 = worth_now;
                }
                pieces.push((out.len(), 0.0));
                piece_words.clear();
                worth_now = 0.0;
            }
        }
        let worth = weights.worth(&token.text, *place);
        if worth > 0.0 && piece_words.insert(&token.text) {
            worth_now += worth;
        }
        group.add(token, worth);
    }
    if let Some(piece) = pieces.last_mut() {
        piece.1 = worth_now;
    }
    if group.count > 0 {
        flush(&group, &mut out, &mut last);
    }
    if last < text.len() && text.len() <= MOST {
        out.extend(&text[last..]);
    }
    let mut best = 0;
    for at in 1..pieces.len() {
        if pieces[at].1 > pieces[best].1 {
            best = at;
        }
    }
    if pieces[best].1 <= 0.0 {
        return Vec::new();
    }
    let end = pieces.get(best + 1).map_or(out.len(), |next| next.0);
    out[pieces[best].0..end].to_vec()
}

/// The piece cut at its marks: what it says, and whether it was found. A page that itself says `<B>` counts as a mark too.
pub fn parts(marked: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    // Where each mark that is still open began.
    let mut open: Vec<usize> = Vec::new();
    let mut rest = marked;
    loop {
        let (start, end) = (rest.find("<B>"), rest.find("</B>"));
        let Some(at) = start.into_iter().chain(end).min() else {
            break;
        };
        out.push((rest[..at].to_owned(), !open.is_empty()));
        if start == Some(at) {
            open.push(out.len());
            rest = &rest[at + 3..];
        } else {
            // A page that itself says "</B>" makes the original crash here.
            open.pop();
            rest = &rest[at + 4..];
        }
    }
    out.push((rest.to_owned(), !open.is_empty()));
    // What is still open at the end is all that is shown.
    out.drain(..open.last().copied().unwrap_or(0));
    out.retain(|(text, _)| !text.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::parts;

    #[test]
    fn marks_in_the_page_itself_count() {
        let told = |marked: &str| -> String {
            let one =
                |(text, found): (String, bool)| if found { format!("[{text}]") } else { text };
            parts(marked).into_iter().map(one).collect()
        };
        assert_eq!(told("a <B>chest</B> here"), "a [chest] here");
        assert_eq!(told("a <B>chest"), "[chest]");
        assert_eq!(told("a <B>big <B>oak</B> chest"), "[big ][oak][ chest]");
        assert_eq!(told(""), "");
    }
}
