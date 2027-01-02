//! From a text to the words that are searched, in 27 languages: the analyzers that the original picks for Minecraft's languages.
use super::endings::{self, change};
use super::letters::{self, each, lower};
use super::snowball;
use super::tokenizer::{Kind, Token, tokens};
use super::words::{self, Set, lists};

/// `Analyzers.LANGUAGES`: Lucene's language. Chinese, Japanese and Korean are cut up the same way, but are searched apart.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Language {
    Arabic,
    Brazilian,
    Bulgarian,
    Catalan,
    Chinese,
    Czech,
    Danish,
    Dutch,
    English,
    Persian,
    Finnish,
    French,
    German,
    Greek,
    Hindi,
    Hungarian,
    Irish,
    Italian,
    Japanese,
    Korean,
    Norwegian,
    Portuguese,
    Romanian,
    Russian,
    Spanish,
    Swedish,
    Turkish,
}

use Language as L;

impl Language {
    /// The language of a game language, or `None` for one that Lucene doesn't have. Those are searched as English.
    pub fn of(game: &str) -> Option<Self> {
        Some(match game {
            "ar_sa" => L::Arabic,
            "bg_bg" => L::Bulgarian,
            "pt_br" => L::Brazilian,
            "en_us" => L::English,
            "de_de" => L::German,
            "ca_es" => L::Catalan,
            "zh_cn" | "zh_hk" | "zh_tw" => L::Chinese,
            "ja_jp" => L::Japanese,
            "ko_kr" => L::Korean,
            "cs_cz" => L::Czech,
            "da_dk" => L::Danish,
            "el_gr" => L::Greek,
            "es_es" => L::Spanish,
            "fa_ir" => L::Persian,
            "fi_fi" => L::Finnish,
            "fr_fr" => L::French,
            "ga_ie" => L::Irish,
            "hi_in" => L::Hindi,
            "hu_hu" => L::Hungarian,
            "it_it" => L::Italian,
            "nl_nl" => L::Dutch,
            "no_no" => L::Norwegian,
            "pt_pt" => L::Portuguese,
            "ro_ro" => L::Romanian,
            "ru_ru" => L::Russian,
            "sv_se" => L::Swedish,
            "tr_tr" => L::Turkish,
            _ => return None,
        })
    }

    /// The name that the original's index has for it.
    pub const fn code(self) -> &'static str {
        match self {
            L::Arabic => "ar",
            L::Brazilian => "br",
            L::Bulgarian => "bg",
            L::Catalan => "ca",
            L::Chinese => "cn",
            L::Czech => "cz",
            L::Danish => "da",
            L::Dutch => "nl",
            L::English => "en",
            L::Persian => "fa",
            L::Finnish => "fi",
            L::French => "fr",
            L::German => "de",
            L::Greek => "gr",
            L::Hindi => "hi",
            L::Hungarian => "hu",
            L::Irish => "ir",
            L::Italian => "it",
            L::Japanese => "jp",
            L::Korean => "ko",
            L::Norwegian => "no",
            L::Portuguese => "pt",
            L::Romanian => "ro",
            L::Russian => "ru",
            L::Spanish => "es",
            L::Swedish => "sw",
            L::Turkish => "tr",
        }
    }

    fn left_out(self) -> &'static str {
        match self {
            L::Arabic => lists::ARABIC,
            L::Brazilian => lists::BRAZILIAN,
            L::Bulgarian => lists::BULGARIAN,
            L::Catalan => lists::CATALAN,
            L::Chinese | L::Japanese | L::Korean => lists::CJK,
            L::Czech => lists::CZECH,
            L::Danish => lists::DANISH,
            L::Dutch => lists::DUTCH,
            L::English => lists::ENGLISH,
            L::Persian => lists::PERSIAN,
            L::Finnish => lists::FINNISH,
            L::French => lists::FRENCH,
            L::German => lists::GERMAN,
            L::Greek => lists::GREEK,
            L::Hindi => lists::HINDI,
            L::Hungarian => lists::HUNGARIAN,
            L::Irish => lists::IRISH,
            L::Italian => lists::ITALIAN,
            L::Norwegian => lists::NORWEGIAN,
            L::Portuguese => lists::PORTUGUESE,
            L::Romanian => lists::ROMANIAN,
            L::Russian => lists::RUSSIAN,
            L::Spanish => lists::SPANISH,
            L::Swedish => lists::SWEDISH,
            L::Turkish => lists::TURKISH,
        }
    }

    /// Short words that are written against the next one with an apostrophe.
    fn articles(self) -> &'static str {
        match self {
            L::Catalan => lists::CATALAN_ARTICLES,
            L::French => lists::FRENCH_ARTICLES,
            L::Irish => lists::IRISH_ARTICLES,
            L::Italian => lists::ITALIAN_ARTICLES,
            _ => "",
        }
    }
}

/// One language, with its lists ready.
pub struct Analyzer {
    language: Language,
    left_out: Set,
    articles: Set,
}

type Word = Vec<u16>;

const fn apostrophe(unit: u16) -> bool {
    matches!(unit, 0x27 | 0x2019)
}

/// `EnglishPossessiveFilter`: "chest's" is "chest".
fn possessive(word: &mut Word) {
    if let [.., 0x27 | 0x2019 | 0xFF07, 0x73 | 0x53] = word[..] {
        word.truncate(word.len() - 2);
    }
}

/// `DecimalDigitFilter`: digits of other scripts become 0 to 9.
fn digits(word: &mut Word) {
    let mut place = 0;
    while place < word.len() {
        let (code, size) = letters::at(word, place);
        if code > 0x7F
            && let Some(value) = letters::digit(code)
        {
            word[place] = 0x30 + value;
            word.drain(place + 1..place + size);
        }
        place += 1;
    }
}

/// `GreekLowerCaseFilter`: small letters without accents, and one kind of sigma.
const fn greek(code: u32) -> Option<u32> {
    Some(match code {
        0x3C2 => 0x3C3,
        0x386 | 0x3AC => 0x3B1,
        0x388 | 0x3AD => 0x3B5,
        0x389 | 0x3AE => 0x3B7,
        0x38A | 0x3AA | 0x3AF | 0x3CA | 0x390 => 0x3B9,
        0x38E | 0x3AB | 0x3CD | 0x3CB | 0x3B0 => 0x3C5,
        0x38C | 0x3CC => 0x3BF,
        0x38F | 0x3CE => 0x3C9,
        0x3A2 => 0x3C2,
        _ => return None,
    })
}

/// `IrishLowerCaseFilter`: "nAthair" is "n-athair".
fn irish(word: &mut Word) {
    let mut from = 0;
    if let [
        0x6E | 0x74,
        0x41 | 0x45 | 0x49 | 0x4F | 0x55 | 0xC1 | 0xC9 | 0xCD | 0xD3 | 0xDA,
        ..,
    ] = word[..]
    {
        word.insert(1, 0x2D);
        from = 2;
    }
    // Java looks at halves of letters here, and a half has no small letter.
    for unit in &mut word[from..] {
        *unit = lower((*unit).into()) as u16;
    }
}

/// `TurkishLowerCaseFilter`: "I" is a letter without a dot, unless a dot follows it.
fn turkish(word: &mut Word) {
    let mut after_i = false;
    let mut place = 0;
    while place < word.len() {
        let (code, size) = letters::at(word, place);
        after_i = code == 0x49 || after_i && letters::mark(code);
        if after_i && code == 0x307 {
            word.remove(place);
            continue;
        }
        if code == 0x49 {
            let dotted = before_dot(&word[place + 1..]);
            word[place] = if dotted { 0x69 } else { 0x131 };
            after_i = dotted;
        } else {
            letters::put(word, place, lower(code));
        }
        place += size;
    }
}

fn before_dot(rest: &[u16]) -> bool {
    let mut place = 0;
    while place < rest.len() {
        let (code, size) = letters::at(rest, place);
        if !letters::mark(code) {
            return false;
        }
        if code == 0x307 {
            return true;
        }
        place += size;
    }
    false
}

/// `StemmerOverrideFilter` with the words that `DutchAnalyzer` has.
fn dutch(word: &mut Word) {
    let known = [
        (units!("fiets"), units!("fiets")),
        (units!("bromfiets"), units!("bromfiets")),
        (units!("ei"), units!("eier")),
        (units!("kind"), units!("kinder")),
    ];
    match known.iter().find(|(from, _)| from == word) {
        Some((_, to)) => *word = to.to_vec(),
        None => snowball::stem::<snowball::Dutch>(word),
    }
}

/// `CJKWidthFilter`: wide Latin letters become normal ones, narrow Japanese letters wide ones.
fn width(word: &mut Word) {
    const WIDE: [u16; 59] = [
        0x30fb, 0x30f2, 0x30a1, 0x30a3, 0x30a5, 0x30a7, 0x30a9, 0x30e3, 0x30e5, 0x30e7, 0x30c3,
        0x30fc, 0x30a2, 0x30a4, 0x30a6, 0x30a8, 0x30aa, 0x30ab, 0x30ad, 0x30af, 0x30b1, 0x30b3,
        0x30b5, 0x30b7, 0x30b9, 0x30bb, 0x30bd, 0x30bf, 0x30c1, 0x30c4, 0x30c6, 0x30c8, 0x30ca,
        0x30cb, 0x30cc, 0x30cd, 0x30ce, 0x30cf, 0x30d2, 0x30d5, 0x30d8, 0x30db, 0x30de, 0x30df,
        0x30e0, 0x30e1, 0x30e2, 0x30e4, 0x30e6, 0x30e8, 0x30e9, 0x30ea, 0x30eb, 0x30ec, 0x30ed,
        0x30ef, 0x30f3, 0x3099, 0x309A,
    ];
    let mut out: Word = Vec::with_capacity(word.len());
    for &unit in &*word {
        match unit {
            0xFF01..=0xFF5E => out.push(unit - 0xFEE0),
            0xFF9E | 0xFF9F if out.last_mut().is_some_and(|last| voiced(last, unit)) => {}
            0xFF65..=0xFF9F => out.push(WIDE[usize::from(unit - 0xFF65)]),
            _ => out.push(unit),
        }
    }
    *word = out;
}

/// Puts the two dots, or the small circle, on the letter before it when it can have them.
const fn voiced(last: &mut u16, sign: u16) -> bool {
    let more = match (sign, *last) {
        (0xFF9E, 0x30A6) => 78,
        (
            0xFF9E,
            0x30AB | 0x30AD | 0x30AF | 0x30B1 | 0x30B3 | 0x30B5 | 0x30B7 | 0x30B9 | 0x30BB | 0x30BD
            | 0x30BF | 0x30C1 | 0x30C4 | 0x30C6 | 0x30C8 | 0x30CF | 0x30D2 | 0x30D5 | 0x30D8
            | 0x30DB | 0x30FD,
        ) => 1,
        (0xFF9E, 0x30EF..=0x30F2) => 8,
        (0xFF9F, 0x30CF | 0x30D2 | 0x30D5 | 0x30D8 | 0x30DB) => 2,
        _ => 0,
    };
    *last += more;
    more > 0
}

/// `CJKBigramFilter`: signs that stand together become every pair of neighbours. One that stands alone stays.
fn pairs(words: Vec<Token>) -> Vec<Token> {
    let mut out = Vec::with_capacity(words.len());
    let mut row: Vec<(Word, usize, usize)> = Vec::new();
    let flush = |row: &mut Vec<(Word, usize, usize)>, out: &mut Vec<Token>| {
        let one = |text: Word, start, end| Token {
            text,
            start,
            end,
            step: 1,
            kind: Kind::Other,
        };
        if let [(text, start, end)] = &row[..] {
            out.push(one(text.clone(), *start, *end));
        }
        for pair in row.windows(2) {
            let text = [&pair[0].0[..], &pair[1].0[..]].concat();
            out.push(one(text, pair[0].1, pair[1].2));
        }
        row.clear();
    };
    for word in words {
        if word.kind == Kind::Other {
            flush(&mut row, &mut out);
            out.push(word);
            continue;
        }
        if row.last().is_some_and(|last| last.2 != word.start) {
            flush(&mut row, &mut out);
        }
        // When the word got shorter or longer, nobody knows any more which sign was where.
        let whole = word.end - word.start != word.text.len();
        let mut place = 0;
        while place < word.text.len() {
            let (_, size) = letters::at(&word.text, place);
            let (start, end) = if whole {
                (word.start, word.end)
            } else {
                (word.start + place, word.start + place + size)
            };
            row.push((word.text[place..place + size].to_vec(), start, end));
            place += size;
        }
    }
    flush(&mut row, &mut out);
    out
}

/// `StopFilter`: the words after a hole know how big it is.
fn leave_out(words: &mut Vec<Token>, which: impl Fn(&Word) -> bool) {
    let mut skipped = 0;
    words.retain_mut(|word| {
        if which(&word.text) {
            skipped += word.step;
            return false;
        }
        word.step += std::mem::take(&mut skipped);
        true
    });
}

impl Analyzer {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            left_out: words::set(language.left_out()),
            articles: words::set(language.articles()),
        }
    }

    pub const fn language(&self) -> Language {
        self.language
    }

    /// `ElisionFilter`: "l'eau" is "eau".
    fn without_article(&self, word: &mut Word) {
        if let Some(place) = word.iter().position(|&unit| apostrophe(unit)) {
            let mut article = word[..place].to_vec();
            each(&mut article, lower);
            if self.articles.contains(&article) {
                word.drain(..=place);
            }
        }
    }

    /// What happens to a word before the words that are left out are taken out.
    fn first(&self, word: &mut Word) {
        match self.language {
            L::English => possessive(word),
            L::Catalan | L::French | L::Irish | L::Italian => self.without_article(word),
            L::Chinese | L::Japanese | L::Korean => width(word),
            L::Turkish => {
                if let Some(place) = word.iter().position(|&unit| apostrophe(unit)) {
                    word.truncate(place);
                }
            }
            _ => {}
        }
        match self.language {
            L::Greek => each(word, |code| greek(code).unwrap_or_else(|| lower(code))),
            L::Irish => irish(word),
            L::Turkish => turkish(word),
            _ => each(word, lower),
        }
        if matches!(self.language, L::Arabic | L::Persian | L::Hindi) {
            digits(word);
        }
        match self.language {
            L::Persian => {
                change(word, endings::arabic::normalizer::normalize);
                change(word, endings::persian::normalizer::normalize);
            }
            L::Hindi => {
                endings::indic::normalize(word);
                change(word, endings::hindi::normalizer::normalize);
            }
            _ => {}
        }
    }

    /// What happens to a word that isn't left out.
    fn last(&self, word: &mut Word) {
        match self.language {
            L::Arabic => {
                change(word, endings::arabic::normalizer::normalize);
                change(word, endings::arabic::stemmer::stem);
            }
            L::Brazilian => {
                if let Some(stem) = endings::brazilian_steps::stem(word) {
                    *word = stem.encode_utf16().collect();
                }
            }
            L::Bulgarian => change(word, endings::bulgarian::stem),
            L::Catalan => snowball::stem::<snowball::Catalan>(word),
            L::Chinese | L::Japanese | L::Korean => {}
            L::Czech => change(word, endings::czech::stem),
            L::Danish => snowball::stem::<snowball::Danish>(word),
            L::Dutch => dutch(word),
            L::English => {
                if let Some(stem) = endings::english::stem(word) {
                    *word = stem;
                }
            }
            L::Persian => change(word, endings::persian::stemmer::stem),
            L::Finnish => snowball::stem::<snowball::Finnish>(word),
            L::French => change(word, endings::french::stem),
            L::German => {
                endings::german_letters::normalize(word);
                change(word, endings::german::stem);
            }
            L::Greek => change(word, endings::greek::stem),
            L::Hindi => change(word, endings::hindi::stemmer::stem),
            L::Hungarian => snowball::stem::<snowball::Hungarian>(word),
            L::Irish => snowball::stem::<snowball::Irish>(word),
            L::Italian => change(word, endings::italian::stem),
            L::Norwegian => snowball::stem::<snowball::Norwegian>(word),
            L::Portuguese => change(word, endings::portuguese::stem),
            L::Romanian => {
                change(word, endings::romanian::normalize);
                snowball::stem::<snowball::Romanian>(word);
            }
            L::Russian => snowball::stem::<snowball::Russian>(word),
            L::Spanish => change(word, endings::spanish::stem),
            L::Swedish => snowball::stem::<snowball::Swedish>(word),
            L::Turkish => snowball::stem::<snowball::Turkish>(word),
        }
    }

    /// The words of a text the way they are kept and looked for.
    pub fn words(&self, text: &[u16]) -> Vec<Token> {
        let mut words = if self.language == L::Persian {
            // Persian has a sign that keeps two letters apart inside a word.
            let spaced = |&unit| if unit == 0x200C { 0x20 } else { unit };
            tokens(&text.iter().map(spaced).collect::<Word>())
        } else {
            tokens(text)
        };
        if self.language == L::Irish {
            // Single letters that Irish puts before a word, also as capitals.
            leave_out(&mut words, |word| {
                word.len() == 1 && matches!(lower(word[0].into()), 0x68 | 0x6E | 0x74)
            });
        }
        for word in &mut words {
            self.first(&mut word.text);
        }
        if matches!(self.language, L::Chinese | L::Japanese | L::Korean) {
            words = pairs(words);
        }
        leave_out(&mut words, |word| self.left_out.contains(word));
        for word in &mut words {
            self.last(&mut word.text);
        }
        words
    }

    /// `Analyzer.normalize`: a piece of a word with stars in it only gets its letters evened out.
    pub fn even(&self, piece: &str) -> Word {
        let mut word: Word = piece.encode_utf16().collect();
        if !matches!(self.language, L::English | L::Turkish) {
            self.first(&mut word);
        } else if self.language == L::Turkish {
            turkish(&mut word);
        } else {
            each(&mut word, lower);
        }
        match self.language {
            L::Arabic => change(&mut word, endings::arabic::normalizer::normalize),
            L::German => endings::german_letters::normalize(&mut word),
            L::Romanian => change(&mut word, endings::romanian::normalize),
            _ => {}
        }
        word
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fmt::Write;

    fn words(language: Language, text: &str) -> Vec<String> {
        let text: Word = text.encode_utf16().collect();
        let words = Analyzer::new(language).words(&text);
        words
            .iter()
            .map(|word| String::from_utf16_lossy(&word.text))
            .collect()
    }

    #[test]
    fn a_word_is_found_in_all_its_shapes() {
        assert_eq!(
            words(L::English, "The chest's Chests, and jumping"),
            ["chest", "chest", "jump"]
        );
        assert_eq!(words(L::French, "l'eau des chevaux"), ["eau", "cheval"]);
        assert_eq!(words(L::Dutch, "de kisten en het kind"), ["kist", "kinder"]);
        assert_eq!(words(L::Japanese, "かなカナ"), ["かな", "なカ", "カナ"]);
    }

    /// Cuts the texts of `texts.py` and writes them next to what `Words.java` wrote: `GUIDEME_WORDS=texts,java`.
    #[test]
    fn beside_java() {
        let Ok(files) = std::env::var("GUIDEME_WORDS") else {
            return;
        };
        let (texts, java) = files.split_once(',').expect("two files");
        let read = |path| std::fs::read_to_string(path).expect("a file");
        let all = [
            L::Arabic,
            L::Brazilian,
            L::Bulgarian,
            L::Catalan,
            L::Chinese,
            L::Czech,
            L::Danish,
            L::Dutch,
            L::English,
            L::Persian,
            L::Finnish,
            L::French,
            L::German,
            L::Greek,
            L::Hindi,
            L::Hungarian,
            L::Irish,
            L::Italian,
            L::Japanese,
            L::Korean,
            L::Norwegian,
            L::Portuguese,
            L::Romanian,
            L::Russian,
            L::Spanish,
            L::Swedish,
            L::Turkish,
        ];
        let ready: HashMap<&str, Analyzer> = all
            .map(|language| (language.code(), Analyzer::new(language)))
            .into();
        let (texts, java) = (read(texts), read(java));
        let (mut same, mut other) = (0, HashMap::<String, Vec<String>>::new());
        for (line, java) in texts.lines().zip(java.split('\n')) {
            // The original's Finnish doesn't work at all.
            if java == "broken" {
                continue;
            }
            let (code, text): (String, String) = serde_json::from_str(line).expect("a text");
            let analyzer = &ready[code.as_str()];
            let mut ours = String::from_utf16_lossy(&analyzer.even(&text));
            for word in analyzer.words(&text.encode_utf16().collect::<Word>()) {
                let shown = String::from_utf16_lossy(&word.text);
                write!(
                    ours,
                    "\u{1}{}:{}:{}:{shown}",
                    word.start, word.end, word.step
                )
                .expect("room");
            }
            let ours = ours.replace('\n', "\\n").replace('\r', "\\r");
            if ours == java {
                same += 1;
            } else {
                let mut parts = ours.split('\u{1}').zip(java.split('\u{1}'));
                let first = parts.find(|(ours, java)| ours != java);
                other.entry(code).or_default().push(format!("{first:?}"));
            }
        }
        for (code, rows) in &other {
            println!("{code}: {} different, such as", rows.len());
            for row in rows.iter().take(4) {
                println!("   {}", row.chars().take(300).collect::<String>());
            }
        }
        println!("{same} the same");
        assert!(other.is_empty() && same > 0);
    }
}
