//! The pages that were read for searching, and which of them fit best: `GuideSearch`, and Lucene's index with `BM25Similarity`.
use super::analysis::{Analyzer, Language};
use super::highlight;
use super::page;
use super::query::{Ask, Clause, Field, parse, tidied};
use crate::guides::{Guide, Page};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

type Word = Vec<u16>;

/// How long it reads pages in one tick.
const PER_TICK: Duration = Duration::from_millis(5);
/// How many pages a search shows.
const MOST: usize = 25;

/// A text of a page as Lucene keeps it: every word in order of the letters, with its places.
#[derive(Default)]
struct Words {
    rows: Vec<(Word, Vec<u32>)>,
    count: u32,
}

impl Words {
    fn new(analyzer: &Analyzer, text: &str) -> Words {
        let tokens = analyzer.words(&text.encode_utf16().collect::<Word>());
        let count = tokens.len() as u32;
        let mut found: HashMap<Word, Vec<u32>> = HashMap::new();
        let mut place = 0;
        for token in tokens {
            place += token.step;
            found.entry(token.text).or_default().push(place);
        }
        let mut rows: Vec<_> = found.into_iter().collect();
        rows.sort_unstable_by(|one, other| one.0.cmp(&other.0));
        Words { rows, count }
    }

    fn places(&self, word: &[u16]) -> Option<&[u32]> {
        let at = self
            .rows
            .binary_search_by(|row| row.0.as_slice().cmp(word))
            .ok()?;
        Some(&self.rows[at].1)
    }
}

/// A page that can be found.
struct Doc {
    guide: Arc<str>,
    page: Arc<str>,
    language: Language,
    title: String,
    text: String,
    title_words: Words,
    text_words: Words,
}

impl Doc {
    fn words(&self, field: Field) -> &Words {
        match field {
            Field::Title => &self.title_words,
            Field::Text => &self.text_words,
        }
    }
}

/// What a search found.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub page: Arc<str>,
    pub title: String,
    /// A piece of the page. `true` marks what was searched for.
    pub piece: Vec<(String, bool)>,
}

struct Task {
    guide: Arc<str>,
    pages: VecDeque<Arc<Page>>,
}

#[derive(Default)]
pub struct Search {
    analyzers: HashMap<Language, Analyzer>,
    docs: Vec<Doc>,
    /// Read, but not to be found yet. That comes when everything is read.
    fresh: Vec<Doc>,
    /// Guides whose old pages go away then.
    gone: HashSet<Arc<str>>,
    tasks: Vec<Task>,
    /// The languages that pages were read in, in the order they came.
    languages: Vec<Language>,
    warned: HashSet<String>,
    started: Option<Instant>,
    read: usize,
}

/// `SmallFloat.intToByte4` and back: how long a text is, with less and less detail.
fn rounded(count: u32) -> f32 {
    const EXACT: u32 = 24;
    if count < EXACT {
        return count as f32;
    }
    let rest = count - EXACT;
    let cut = rest.checked_ilog2().unwrap_or(0).saturating_sub(3);
    (EXACT + (rest >> cut << cut)) as f32
}

/// The order that Java's `HashSet` has for these. A set of more than 12 has more places.
fn in_java_order(languages: &[Language]) -> Vec<Language> {
    let places = if languages.len() > 12 { 32 } else { 16 };
    let place = |language: &Language| {
        let code = language.code().bytes();
        code.fold(0, |hash, letter| hash * 31 + u32::from(letter)) % places
    };
    let mut languages = languages.to_vec();
    languages.sort_by_key(place);
    languages
}

/// How one question rates the pages.
struct Rating<'a> {
    ask: &'a Ask,
    field: Field,
    weight: f32,
    /// Pages with this text, and how long it is on average.
    long: f32,
    any: Vec<Rating<'a>>,
}

impl<'a> Rating<'a> {
    fn new(docs: &[Doc], clause: &Clause, ask: &'a Ask, worth: f32) -> Rating<'a> {
        let mine = || docs.iter().filter(|doc| doc.language == clause.language);
        let words = || {
            mine()
                .map(|doc| doc.words(clause.field))
                .filter(|words| words.count > 0)
        };
        let count = words().count();
        let sum: u64 = words().map(|words| u64::from(words.count)).sum();
        let rare = |word: &[u16]| {
            let with = words().filter(|words| words.places(word).is_some()).count() as f64;
            (1.0 + (count as f64 - with + 0.5) / (with + 0.5)).ln() as f32
        };
        let (weight, any) = match ask {
            Ask::Word(word) => (worth * rare(word), Vec::new()),
            Ask::Phrase(all) => {
                let sum: f64 = all.iter().map(|(word, _)| f64::from(rare(word))).sum();
                (worth * sum as f32, Vec::new())
            }
            Ask::Pattern(_) => (worth, Vec::new()),
            Ask::Any(asks) => {
                let one =
                    |(ask, more): &'a (Ask, f32)| Rating::new(docs, clause, ask, worth * more);
                (worth, asks.iter().map(one).collect())
            }
        };
        Rating {
            ask,
            field: clause.field,
            weight,
            long: (sum as f64 / count as f64) as f32,
            any,
        }
    }

    /// `BM25Scorer.doScore`.
    fn score(&self, times: usize, count: u32) -> f32 {
        const K1: f32 = 1.2;
        const B: f32 = 0.75;
        let length = 1.0 / (K1 * ((1.0 - B) + B * rounded(count) / self.long));
        self.weight - self.weight / (1.0 + times as f32 * length)
    }

    fn rate(&self, doc: &Doc) -> Option<f32> {
        let words = doc.words(self.field);
        match self.ask {
            Ask::Word(word) => Some(self.score(words.places(word)?.len(), words.count)),
            Ask::Phrase(all) => {
                let rows: Option<Vec<_>> = all.iter().map(|(word, _)| words.places(word)).collect();
                let rows = rows?;
                let (first, from) = (rows[0], all[0].1);
                let fits = |&&start: &&u32| {
                    let mut row = rows.iter().zip(all);
                    row.all(|(row, (_, place))| row.binary_search(&(start + place - from)).is_ok())
                };
                let times = first.iter().filter(fits).count();
                (times > 0).then(|| self.score(times, words.count))
            }
            Ask::Pattern(pattern) => {
                let from = words.rows.partition_point(|row| row.0 < pattern.start);
                let near = words.rows[from..]
                    .iter()
                    .take_while(|row| row.0.starts_with(&pattern.start));
                let fits = near.into_iter().any(|row| pattern.fits(&row.0));
                fits.then_some(self.weight)
            }
            Ask::Any(_) => sum(&self.any, doc),
        }
    }
}

fn sum(ratings: &[Rating<'_>], doc: &Doc) -> Option<f32> {
    let mut found = None;
    for rating in ratings {
        if let Some(score) = rating.rate(doc) {
            *found.get_or_insert(0.0) += f64::from(score);
        }
    }
    found.map(|sum: f64| sum as f32)
}

impl Search {
    /// `getLuceneLanguageFromMinecraft`.
    fn language(&mut self, game: &str) -> Language {
        Language::of(game).unwrap_or_else(|| {
            if self.warned.insert(game.to_owned()) {
                say!(
                    "[guideme] Minecraft language '{game}' has unknown and will be treated as english for the purposes of search."
                );
            }
            Language::English
        })
    }

    fn analyzer(&mut self, language: Language) -> &Analyzer {
        self.analyzers
            .entry(language)
            .or_insert_with(|| Analyzer::new(language))
    }

    /// Reads a guide again, a bit in every tick.
    pub fn index(&mut self, guide: &Guide) {
        self.gone.insert(guide.id.clone());
        self.fresh.retain(|doc| doc.guide != guide.id);
        if self.tasks.is_empty() {
            self.started = Some(Instant::now());
            self.read = 0;
        }
        self.tasks.retain(|task| task.guide != guide.id);
        self.tasks.push(Task {
            guide: guide.id.clone(),
            pages: guide.pages.values().cloned().collect(),
        });
    }

    /// `processWork`.
    pub fn work(&mut self) {
        if self.tasks.is_empty() {
            return;
        }
        let start = Instant::now();
        while let Some(task) = self.tasks.first_mut() {
            if start.elapsed() >= PER_TICK {
                return;
            }
            let guide = task.guide.clone();
            let Some(page) = task.pages.pop_front() else {
                self.tasks.remove(0);
                continue;
            };
            let (title, text, wrong) = page::read(&page);
            for wrong in wrong {
                say!("[guideme] {wrong}");
            }
            self.add(guide, page.id.clone(), &page.language, title, text);
            self.read += 1;
        }
        self.publish();
        let took = self.started.map(|started| started.elapsed());
        say!(
            "[guideme] Indexing of {} pages finished in {:?}",
            self.read,
            took.unwrap_or_default()
        );
    }

    fn add(&mut self, guide: Arc<str>, page: Arc<str>, game: &str, title: String, text: String) {
        let language = self.language(game);
        let analyzer = self.analyzer(language);
        let doc = Doc {
            title_words: Words::new(analyzer, &title),
            text_words: Words::new(analyzer, &text),
            guide,
            page,
            language,
            title,
            text,
        };
        self.fresh.push(doc);
        if !self.languages.contains(&language) {
            self.languages.push(language);
        }
    }

    fn publish(&mut self) {
        let gone = std::mem::take(&mut self.gone);
        // Lucene goes on counting them for how rare a word is when another guide became ready in the same moment, until it tidies up in
        // the background. Then a page can end up a place higher or lower than here. `cases.py overlap` shows it.
        self.docs.retain(|doc| !gone.contains(&doc.guide));
        self.docs.append(&mut self.fresh);
    }

    /// `searchGuide`: the best pages of a guide first. `game` is the language the game is in.
    pub fn find(&mut self, text: &str, guide: &str, game: &str) -> Vec<Found> {
        let found = self.rated(text, guide);
        if found.is_empty() {
            return Vec::new();
        }
        let shown = self.language(game);
        self.analyzer(shown);
        let clauses = self.asked(text);
        let analyzer = &self.analyzers[&shown];
        let one = |(at, _): (usize, f32)| {
            let doc = &self.docs[at];
            let text: Word = doc.text.encode_utf16().collect();
            let piece = highlight::best(&clauses, guide, &text, analyzer.words(&text));
            Found {
                page: doc.page.clone(),
                title: doc.title.clone(),
                piece: highlight::parts(&String::from_utf16_lossy(&piece)),
            }
        };
        found.into_iter().map(one).collect()
    }

    fn asked(&self, text: &str) -> Vec<Clause> {
        let languages = in_java_order(&self.languages);
        parse(
            text,
            languages.iter().map(|language| &self.analyzers[language]),
        )
    }

    /// The places of the best pages in `docs`, and what each is worth.
    fn rated(&self, text: &str, guide: &str) -> Vec<(usize, f32)> {
        if text.is_empty() {
            return Vec::new();
        }
        let clauses = tidied(self.asked(text));
        let rating = |clause| Rating::new(&self.docs, clause, &clause.ask, clause.worth);
        let ratings: Vec<(Language, Rating<'_>)> = clauses
            .iter()
            .map(|clause| (clause.language, rating(clause)))
            .collect();
        let mut found = Vec::new();
        for (at, doc) in self.docs.iter().enumerate() {
            if &*doc.guide != guide {
                continue;
            }
            let mut worth = None;
            for (language, rating) in &ratings {
                if *language == doc.language
                    && let Some(score) = rating.rate(doc)
                {
                    *worth.get_or_insert(0.0) += f64::from(score);
                }
            }
            if let Some(worth) = worth {
                found.push((at, worth as f32));
            }
        }
        // Pages that are worth the same stay in the order they were read.
        found.sort_by(|one, other| other.1.total_cmp(&one.1));
        found.truncate(MOST);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write;

    fn search(pages: &[(&str, &str, &str)]) -> Search {
        let mut search = Search::default();
        for (page, title, text) in pages {
            let (title, text) = ((*title).to_owned(), (*text).to_owned());
            search.add("a:b".into(), (*page).into(), "en_us", title, text);
        }
        search.publish();
        search
    }

    #[test]
    fn a_title_counts_more_than_the_text() {
        let mut search = search(&[
            ("a:one", "Wood", "A chest is made of planks."),
            ("a:two", "Chests", "They hold things."),
            ("a:three", "Stone", "Nothing here."),
        ]);
        let found = search.find("chest", "a:b", "en_us");
        let pages: Vec<&str> = found.iter().map(|found| &*found.page).collect();
        assert_eq!(pages, ["a:two", "a:one"]);
        let piece = [
            ("A ", false),
            ("chest", true),
            (" is made of planks.", false),
        ];
        assert_eq!(
            found[1].piece,
            piece.map(|(text, marked)| (text.to_owned(), marked))
        );
        // Half a word is enough, and a word that is always left out doesn't matter.
        assert_eq!(search.find("che", "a:b", "en_us").len(), 2);
        for asked in ["the chest", "chest of", "\"the\" chest"] {
            assert_eq!(
                search.find(asked, "a:b", "en_us")[..2],
                found[..],
                "{asked}"
            );
        }
        assert!(search.find("chest", "a:other", "en_us").is_empty());
    }

    /// Runs what `cases.py` made and `Search.java` ran: `GUIDEME_SEARCH=cases,java`.
    #[test]
    fn beside_java() {
        let Ok(files) = std::env::var("GUIDEME_SEARCH") else {
            return;
        };
        let (cases, java) = files.split_once(',').expect("two files");
        let read = |path| std::fs::read_to_string(path).expect("a file");
        let (cases, java) = (read(cases), read(java));
        let mut java = java.lines();
        let mut search = Search::default();
        let (mut same, mut other, mut close, mut crashed, mut left_out) = (0, 0, 0, 0, 0);
        for case in cases.lines() {
            let case: Vec<String> = serde_json::from_str(case).expect("a case");
            let part = |at: usize| case[at].as_str();
            match part(0) {
                "new" => search = Search::default(),
                "drop" => {
                    search.gone.insert(part(1).into());
                }
                "page" => {
                    let (title, text) = (case[4].clone(), case[5].clone());
                    search.add(part(1).into(), part(2).into(), part(3), title, text);
                }
                "ready" => search.publish(),
                "find" => {
                    let found = search.find(part(3), part(1), part(2));
                    let rated = search.rated(part(3), part(1));
                    let mut ours = Vec::new();
                    for (found, (_, worth)) in found.iter().zip(&rated) {
                        let mut row = format!("{} {}", found.page, worth.to_bits());
                        for (text, marked) in &found.piece {
                            write!(row, "|{}{text}", u8::from(*marked)).expect("room");
                        }
                        ours.push(row);
                    }
                    let mut java: Vec<String> =
                        serde_json::from_str(java.next().expect("a line")).expect("a list");
                    let stopped = |own: &Analyzer| super::super::query::stops_java(part(3), own);
                    if java.is_empty() && !ours.is_empty() && search.analyzers.values().any(stopped)
                    {
                        // One word that is always left out, such as "the", stops the original.
                        left_out += 1;
                        continue;
                    }
                    for (java, ours) in java.iter_mut().zip(&ours) {
                        // `*` on a page with more than 1024 different words is too much for Lucene.
                        if java.ends_with("|0CRASH") {
                            crashed += 1;
                            java.clone_from(ours);
                        }
                    }
                    let bare = |rows: &[String]| -> Vec<String> {
                        let row = |row: &String| {
                            let (page, rest) = row.split_once(' ').expect("a page");
                            let at = rest.find('|').unwrap_or(rest.len());
                            format!("{page}{}", &rest[at..])
                        };
                        rows.iter().map(row).collect()
                    };
                    if ours == java {
                        same += 1;
                    } else if bare(&ours) == bare(&java) {
                        close += 1;
                        if close < 4 {
                            println!("{case:?}: only the worth\n  {ours:?}\n  {java:?}");
                        }
                    } else {
                        other += 1;
                        if other < 12 {
                            println!("{case:?}");
                            println!("  ours {:.900}", format!("{ours:?}"));
                            println!("  java {:.900}", format!("{java:?}"));
                        }
                    }
                }
                other => panic!("{other}"),
            }
        }
        println!(
            "{same} the same, {close} with a tiny other worth, {other} different, {crashed} pages crashed in Java, {left_out} only found in ours"
        );
        // The last digit of a worth may be another one, as long as the pages keep their order.
        assert!(other == 0 && close * 1000 <= same);
    }
}
