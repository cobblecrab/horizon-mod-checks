//! `Configuration`: the `config/<mod>.cfg` files of Shadows_of_Fire's mods. A file that's fine stays as it is, to the letter.
use std::{
    fs,
    path::{Path, PathBuf},
};

use mod_api::{InstanceDirectory, RegistrationContext};

use crate::json::java_float;

/// The line above and below a category's comment.
const LINE: &str = "##########################################################################################################";
const NEW_LINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// What a setting is. Its letter comes before the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Integer,
    Boolean,
    Double,
    Color,
    ModId,
}

impl Kind {
    const LETTERS: [(char, Self); 6] =
        [('S', Self::Text), ('I', Self::Integer), ('B', Self::Boolean), ('D', Self::Double), ('C', Self::Color), ('M', Self::ModId)];

    fn of(letter: char) -> Self {
        Self::LETTERS.iter().find(|(known, _)| *known == letter).map_or(Self::Text, |(_, kind)| *kind)
    }

    fn letter(self) -> char {
        Self::LETTERS[self as usize].0
    }
}

#[derive(Clone, Debug)]
struct Property {
    name: String,
    value: String,
    /// The lines, for a list.
    values: Option<Vec<String>>,
    kind: Option<Kind>,
    comment: Option<String>,
}

#[derive(Debug, Default)]
struct Category {
    name: String,
    parent: Option<usize>,
    children: Vec<usize>,
    comment: Option<String>,
    properties: Vec<Property>,
}

impl Category {
    fn put(&mut self, property: Property) {
        match self.properties.iter_mut().find(|known| known.name == property.name) {
            Some(known) => *known = property,
            None => self.properties.push(property),
        }
    }
}

pub struct Config {
    file: PathBuf,
    title: String,
    comment: Option<String>,
    categories: Vec<Category>,
    changed: bool,
}

/// The game's folder, for files that are read while the mods register.
pub fn game_folder(context: &RegistrationContext) -> Option<PathBuf> {
    match context.instance_dir() {
        #[cfg(unix)]
        Ok(InstanceDirectory::Unix(bytes)) => {
            Some(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(bytes.clone()).into())
        }
        #[cfg(windows)]
        Ok(InstanceDirectory::Windows(units)) => {
            Some(<std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(units).into())
        }
        _ => None,
    }
}

fn java_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\u{1c}'..=' ') || c.is_whitespace() && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}')
}

fn in_a_name(c: char) -> bool {
    c.is_alphanumeric() || "._-".contains(c)
}

fn quoted(name: &str) -> String {
    if name.chars().all(in_a_name) { name.to_owned() } else { format!("\"{name}\"") }
}

/// `Integer.parseInt`, which knows the digits of every alphabet.
fn java_int(text: &str) -> Option<i32> {
    /// Where the 0 of each of them is. The other nine come right after it.
    const ZEROS: [u16; 36] = [
        0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66, 0xde6, 0xe50, 0xed0, 0xf20, 0x1040, 0x1090, 0x17e0,
        0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0, 0xff10,
    ];
    let digit = |c: char| {
        let place = ZEROS.iter().find_map(|zero| (c as u32).checked_sub(u32::from(*zero)).filter(|place| *place < 10));
        place.and_then(|place| char::from_digit(place, 10)).unwrap_or(c)
    };
    text.chars().map(digit).collect::<String>().parse().ok()
}

/// `Float.parseFloat`.
fn java_number(text: &str) -> Option<f32> {
    let text = text.trim_matches(|c| c <= ' ');
    let bare = text.strip_prefix(['+', '-']).unwrap_or(text);
    let sign = if text.starts_with('-') { -1.0 } else { 1.0 };
    let short = |number| str::strip_suffix(number, ['f', 'F', 'd', 'D']).unwrap_or(number);
    let number = match bare {
        "NaN" => f32::NAN,
        "Infinity" => f32::INFINITY,
        _ if bare.starts_with("0x") || bare.starts_with("0X") => {
            // 0x1.8p3 is 1.5 times 2 three times. The p has to be there.
            let (digits, power) = short(&bare[2..]).split_once(['p', 'P'])?;
            let (before, behind) = digits.split_once('.').unwrap_or((digits, ""));
            let mut number = 0.0;
            for digit in before.chars().chain(behind.chars()) {
                number = number * 16.0 + f64::from(digit.to_digit(16)?);
            }
            let power = power.parse::<i32>().ok().filter(|_| !digits.trim_matches('.').is_empty())?;
            (number * 2f64.powi(power.saturating_sub(4 * i32::try_from(behind.len()).ok()?))) as f32
        }
        _ if bare.starts_with(|c: char| c.is_ascii_digit() || c == '.') => short(bare).parse().ok()?,
        _ => return None,
    };
    Some(sign * number)
}

impl Config {
    /// `config/<name>.cfg` in the game's folder, read. When it can't be, it's put aside and there's a new one.
    pub fn open(game_folder: &Path, name: &str) -> Self {
        let file = game_folder.join("config").join(format!("{name}.cfg"));
        let mut config = Self { file, title: String::new(), comment: None, categories: Vec::new(), changed: false };
        if let Err(error) = config.load() {
            let aside = PathBuf::from(format!("{}_{}.errored", config.file.display(), crate::clock::now()));
            let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            log::error!(
                "An exception occurred while loading config file {}. This file will be renamed to {} and a new config file will be generated. {error}",
                name(&config.file),
                name(&aside)
            );
            let _ = fs::rename(&config.file, aside);
            config.categories.clear();
            if let Err(error) = config.load() {
                log::error!("Error while loading config {}. {error}", name(&config.file));
            }
        }
        config
    }

    /// The first line of the file.
    pub fn title(&mut self, title: &str) {
        self.title = title.to_owned();
    }

    /// What comes below the title.
    pub fn comment(&mut self, comment: &str) {
        self.comment = Some(comment.to_owned());
    }

    fn load(&mut self) -> Result<(), String> {
        let told = |error: std::io::Error| log::error!("Error while loading config {}. {error}", self.file.display());
        if let Some(folder) = self.file.parent() {
            let _ = fs::create_dir_all(folder);
        }
        if !self.file.exists() {
            self.categories.clear();
            if let Err(error) = fs::write(&self.file, "") {
                told(error);
            }
            return Ok(());
        }
        let bytes = fs::read(&self.file).map_err(told).unwrap_or_default();
        let read = self.parse(&String::from_utf8_lossy(&bytes));
        self.changed = false;
        read
    }

    fn full_name(&self, name: &str, parent: Option<usize>) -> String {
        parent.map_or_else(|| name.to_owned(), |parent| format!("{}.{name}", self.full_name(&self.categories[parent].name, self.categories[parent].parent)))
    }

    fn find(&self, full: &str) -> Option<usize> {
        (0..self.categories.len()).find(|at| self.full_name(&self.categories[*at].name, self.categories[*at].parent) == full)
    }

    fn add(&mut self, name: &str, parent: Option<usize>) -> usize {
        let place = self.categories.len();
        self.categories.push(Category { name: name.to_owned(), parent, ..Category::default() });
        if let Some(parent) = parent {
            self.categories[parent].children.push(place);
        }
        place
    }

    fn parse(&mut self, text: &str) -> Result<(), String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n").replace('\r', "\n");
        let mut category: Option<usize> = None;
        let mut kind = None;
        let mut list: Option<Vec<String>> = None;
        let mut name = String::new();
        for (number, line) in (1..).zip(text.lines()) {
            let letters: Vec<char> = line.chars().collect();
            let wrong = |what: &str| Err(format!("{what} in line {number}"));
            // What a name can be made of so far: its first letter and its last.
            let mut span: Option<(usize, usize)> = None;
            let named = |span: Option<(usize, usize)>| span.map(|(start, end)| letters[start..=end].iter().collect::<String>()).ok_or(format!("No name in line {number}"));
            let (mut skip, mut in_quotes, mut first) = (false, false, true);
            let mut i = 0;
            while i < letters.len() && !skip {
                let c = letters[i];
                if in_a_name(c) || in_quotes && c != '"' {
                    span = Some((span.map_or(i, |(start, _)| start), i));
                    first = false;
                } else if !java_space(c) {
                    match c {
                        // Everything is fine in a list, but for `<` at the end of a line and `>` at the start.
                        '<' if list.is_some() == (i + 1 == letters.len()) => {
                            return wrong("Malformed list property");
                        }
                        '<' if list.is_none() => {
                            name = named(span)?;
                            if category.is_none() {
                                return wrong(&format!("'{name}' has no scope"));
                            }
                            list = Some(Vec::new());
                            skip = true;
                        }
                        '>' if first => {
                            let (Some(values), Some(category)) = (list.take(), category) else {
                                return wrong("Malformed list property");
                            };
                            let property = Property {
                                name: std::mem::take(&mut name),
                                value: String::new(),
                                values: Some(values),
                                kind: kind.take(),
                                comment: None,
                            };
                            self.categories[category].put(property);
                        }
                        '>' if list.is_none() => return wrong("Malformed list property"),
                        _ if list.is_some() => {}
                        '#' => {
                            skip = true;
                            continue;
                        }
                        // A second quote doesn't end a name of nothing.
                        '"' => in_quotes = span.is_none(),
                        '{' => {
                            let name = named(span)?.to_lowercase();
                            let known = self.find(&self.full_name(&name, category));
                            category = Some(known.unwrap_or_else(|| self.add(&name, category)));
                        }
                        '}' => match category {
                            Some(at) => category = self.categories[at].parent,
                            None => {
                                return wrong("Config file corrupt, attempted to close to many categories");
                            }
                        },
                        '=' => {
                            let name = named(span)?;
                            let Some(category) = category else {
                                return wrong(&format!("'{name}' has no scope"));
                            };
                            let value = letters[i + 1..].iter().collect();
                            self.categories[category].put(Property { name, value, values: None, kind, comment: None });
                            i = letters.len();
                        }
                        ':' => {
                            kind = named(span)?.chars().next().map(Kind::of);
                            span = None;
                        }
                        '~' => {}
                        _ => return wrong(&format!("Unknown character '{c}'")),
                    }
                    first = false;
                }
                i += 1;
            }
            if in_quotes {
                return wrong("Unmatched quote");
            }
            if let Some(list) = list.as_mut().filter(|_| !skip) {
                list.push(line.trim_matches(|c| c <= ' ').to_owned());
            }
        }
        Ok(())
    }

    fn category(&mut self, full: &str) -> usize {
        let full = full.to_lowercase();
        if let Some(known) = self.find(&full) {
            return known;
        }
        let mut place = None;
        for name in full.split('.') {
            let known = self.find(&self.full_name(name, place));
            place = Some(known.unwrap_or_else(|| {
                self.changed = true;
                self.add(name, place)
            }));
        }
        place.unwrap_or_default()
    }

    /// What's above a category in the file.
    pub fn category_comment(&mut self, category: &str, comment: &str) {
        let place = self.category(category);
        self.categories[place].comment = Some(comment.to_owned());
    }

    /// The setting, made when it isn't there.
    fn property(&mut self, category: &str, name: &str, usual: &str, kind: Kind) -> &mut Property {
        let category = self.category(category);
        let properties = &mut self.categories[category].properties;
        let place = properties.iter().position(|known| known.name == name).unwrap_or_else(|| {
            self.changed = true;
            properties.push(Property { name: name.to_owned(), value: usual.to_owned(), values: None, kind: None, comment: None });
            properties.len() - 1
        });
        let property = &mut properties[place];
        if property.kind.is_none() {
            // Written without a letter: from now on it has one.
            self.changed = true;
            property.kind = Some(kind);
            property.values = None;
        }
        property
    }

    pub fn boolean(&mut self, name: &str, category: &str, usual: bool, comment: &str) -> bool {
        let text = usual.to_string();
        let property = self.property(category, name, &text, Kind::Boolean);
        property.comment = Some(format!("{comment}\nDefault: {text}"));
        match property.value.to_lowercase().as_str() {
            "true" => true,
            "false" => false,
            _ => {
                property.value = text;
                self.changed = true;
                usual
            }
        }
    }

    /// A number outside `least` and `most` stays in the file, but doesn't count.
    pub fn int(&mut self, name: &str, category: &str, usual: i32, least: i32, most: i32, comment: &str) -> i32 {
        let property = self.property(category, name, &usual.to_string(), Kind::Integer);
        property.comment = Some(format!("{comment}\nDefault: {usual}; Range: [{least} ~ {most}]"));
        let number = java_int(&property.value);
        if number.is_none() {
            property.value = usual.to_string();
            self.changed = true;
        }
        number.unwrap_or(usual).min(most).max(least)
    }

    /// Its letter is S, and what isn't a number stays in the file.
    pub fn float(&mut self, name: &str, category: &str, usual: f32, least: f32, most: f32, comment: &str) -> f32 {
        let [shown, low, high] = [usual, least, most].map(java_float);
        let property = self.property(category, name, &shown, Kind::Text);
        property.comment = Some(format!("{comment}\nDefault: {shown}; Range: [{low} ~ {high}]"));
        match java_number(&property.value) {
            Some(number) if number.is_nan() => number,
            Some(number) => number.max(least).min(most),
            None => {
                log::error!("Failed to get float for {name}/{category}");
                usual
            }
        }
    }

    pub fn string(&mut self, name: &str, category: &str, usual: &str, comment: &str) -> String {
        let property = self.property(category, name, usual, Kind::Text);
        property.comment = Some(format!("{comment}\nDefault: {usual}"));
        property.value.clone()
    }

    pub fn strings(&mut self, name: &str, category: &str, usual: &[&str], comment: &str) -> Vec<String> {
        let new = {
            let place = self.category(category);
            !self.categories[place].properties.iter().any(|known| known.name == name)
        };
        let property = self.property(category, name, "", Kind::Text);
        if new {
            property.values = Some(usual.iter().map(|&line| line.to_owned()).collect());
        }
        let shown = if usual.is_empty() { "[".to_owned() } else { format!("[{}]", usual.join("], [")) };
        property.comment = Some(format!("{comment}\nDefault: {shown}"));
        property.values.clone().unwrap_or_default()
    }

    /// Changes a setting. What's written above it is gone until the file is written after it was asked for again.
    pub fn set(&mut self, category: &str, name: &str, value: &str, kind: Kind) {
        let property = self.property(category, name, value, kind);
        property.value = value.to_owned();
        property.comment = None;
        self.changed = true;
    }

    pub fn changed(&self) -> bool {
        self.changed
    }

    /// The whole file.
    pub fn written(&self) -> String {
        let mut out = String::new();
        let mut line = |text: &str| {
            out.push_str(text);
            out.push_str(NEW_LINE);
        };
        line("# File Specification: https://gist.github.com/Shadows-of-Fire/88ac714a758636c57a52e32ace5474c1");
        line("");
        line(&format!("# {}", self.title));
        line("");
        if let Some(comment) = &self.comment {
            comment.split('\n').filter(|_| !comment.is_empty()).for_each(|text| line(&format!("# {text}")));
            line("");
            line("");
        }
        for (place, category) in self.categories.iter().enumerate() {
            if category.parent.is_none() {
                self.write(place, 0, &mut line);
                line("");
            }
        }
        out
    }

    fn write(&self, place: usize, depth: usize, line: &mut impl FnMut(&str)) {
        let [here, inside, deeper] = [0, 1, 2].map(|more| "    ".repeat(depth + more));
        let category = &self.categories[place];
        let lines = |comment: &str| comment.replace("\r\n", "\n").split('\n').map(str::to_owned).collect::<Vec<_>>();
        if let Some(comment) = category.comment.as_deref().filter(|comment| !comment.is_empty()) {
            line(&format!("{here}{LINE}"));
            line(&format!("{here}# {}", category.name));
            line(&format!("{here}#--------------------------------------------------------------------------------------------------------#"));
            lines(comment).iter().for_each(|text| line(&format!("{here}# {text}")));
            line(&format!("{here}{LINE}"));
            line("");
        }
        line(&format!("{here}{} {{", quoted(&category.name)));
        for (at, property) in category.properties.iter().enumerate() {
            if let Some(comment) = property.comment.as_deref().filter(|comment| !comment.is_empty()) {
                if at != 0 {
                    line("");
                }
                lines(comment).iter().for_each(|text| line(&format!("{inside}# {text}")));
            }
            let name = match property.kind {
                Some(kind) => format!("{}:{}", kind.letter(), quoted(&property.name)),
                None => quoted(&property.name),
            };
            match &property.values {
                Some(values) => {
                    line(&format!("{inside}{name} <"));
                    values.iter().for_each(|value| line(&format!("{deeper}{value}")));
                    line(&format!("{inside} >"));
                }
                None => line(&format!("{inside}{name}={}", property.value)),
            }
        }
        if !category.children.is_empty() {
            line("");
        }
        for child in &category.children {
            self.write(*child, depth + 1, line);
        }
        line(&format!("{here}}}"));
        line("");
    }

    pub fn save(&mut self) {
        if let Err(error) = fs::write(&self.file, self.written()) {
            log::error!("Error while saving config {}. {error}", self.file.display());
        }
    }

    /// Writes the file when something in it wasn't there or wasn't right.
    pub fn save_changes(&mut self) {
        if self.changed {
            self.save();
            self.changed = false;
        }
    }
}

#[cfg(test)]
#[path = "cfg_tests.rs"]
mod tests;
