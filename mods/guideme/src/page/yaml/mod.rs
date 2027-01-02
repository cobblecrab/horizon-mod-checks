//! Reads the settings at the top of a page.
//!
//! The original reads them with SnakeYAML 1.33, which follows the older YAML 1.1: `yes` is true, `010` is 8 and
//! `1:30` is 90. This does the same steps in the same order. `beside_java.rs` compares the two.

pub(crate) mod number;
mod scan;

#[cfg(test)]
mod beside_java;

pub use number::Whole;
use scan::{Scanner, Token};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// Why the settings can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail(pub String);

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

type Pairs = Arc<[(Yaml, Yaml)]>;

#[derive(Debug, Clone)]
pub enum Yaml {
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    Big(Whole),
    Float(f64),
    Text(Arc<str>),
    Bytes(Arc<[u8]>),
    /// Milliseconds since 1970.
    Date(i64),
    List(Arc<[Yaml]>),
    Map(Pairs),
    Set(Arc<[Yaml]>),
    /// A list of pairs, which is no map.
    Pairs(Pairs),
    /// Something that holds itself.
    Again(usize),
}

impl Yaml {
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn map(&self) -> Option<&[(Yaml, Yaml)]> {
        match self {
            Self::Map(pairs) => Some(pairs),
            _ => None,
        }
    }

    /// `Number.intValue`.
    pub fn int(&self) -> Option<i32> {
        match self {
            Self::Int(number) => Some(*number),
            Self::Long(number) => Some(*number as i32),
            Self::Big(number) => Some(number.low_int()),
            Self::Float(number) => Some(*number as i32),
            _ => None,
        }
    }
}

/// Java's `equals`, for keys.
impl PartialEq for Yaml {
    fn eq(&self, other: &Self) -> bool {
        let found_in = |all: &[Self], one: &Self| all.contains(one);
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Long(a), Self::Long(b)) | (Self::Date(a), Self::Date(b)) => a == b,
            (Self::Big(a), Self::Big(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => {
                a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
            }
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Bytes(a), Self::Bytes(b)) => Arc::ptr_eq(a, b),
            (Self::List(a), Self::List(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::Set(a), Self::Set(b)) => {
                a.len() == b.len() && a.iter().all(|one| found_in(b, one))
            }
            (Self::Map(a), Self::Map(b)) => {
                a.len() == b.len() && a.iter().all(|pair| b.contains(pair))
            }
            (Self::Pairs(a), Self::Pairs(b)) => Arc::ptr_eq(a, b),
            (Self::Again(a), Self::Again(b)) => a == b,
            _ => false,
        }
    }
}

/// `new Yaml(new SafeConstructor()).load(text)`.
pub fn load(text: &str) -> Result<Yaml, Fail> {
    let mut reader = Reader {
        scanner: Scanner::new(text)?,
        tags: HashMap::from([
            ("!".to_owned(), "!".to_owned()),
            ("!!".to_owned(), YAML.to_owned()),
        ]),
        nodes: Vec::new(),
        anchors: HashMap::new(),
        open: HashSet::new(),
        aliases: 0,
        depth: 0,
    };
    let Some(root) = reader.document()? else {
        return Ok(Yaml::Null);
    };
    let count = reader.nodes.len();
    Maker {
        nodes: reader.nodes,
        made: vec![None; count],
        busy: vec![false; count],
    }
    .make(root)
}

const YAML: &str = "tag:yaml.org,2002:";

#[derive(Debug, Clone)]
struct Node {
    /// What follows `tag:yaml.org,2002:`, or `!` and another tag whole.
    tag: String,
    kind: Kind,
    /// It holds itself.
    again: bool,
    merged: bool,
    /// How often its pairs were changed.
    changes: usize,
}

#[derive(Debug, Clone)]
enum Kind {
    Scalar(String),
    Sequence(Vec<usize>),
    Mapping(Vec<(usize, usize)>),
}

struct Reader {
    scanner: Scanner,
    tags: HashMap<String, String>,
    nodes: Vec<Node>,
    anchors: HashMap<String, usize>,
    open: HashSet<usize>,
    aliases: usize,
    depth: usize,
}

/// Whether the next token is one of these.
macro_rules! next_is {
    ($reader:expr, $($token:pat_param)|+) => {
        matches!($reader.scanner.first()?, $($token)|+)
    };
}

impl Reader {
    fn expected<T>(&mut self, expected: &str) -> Result<T, Fail> {
        let found = format!(
            "expected {expected}, but found '{:?}'",
            self.scanner.first()?
        );
        self.scanner.fail(found)
    }

    fn document(&mut self) -> Result<Option<usize>, Fail> {
        let mut explicit = false;
        if next_is!(
            self,
            Token::Version(..) | Token::TagShort(..) | Token::OtherDirective | Token::DocumentStart
        ) {
            self.directives()?;
            explicit = true;
        } else if next_is!(self, Token::StreamEnd) {
            return Ok(None);
        }
        if explicit && next_is!(self, Token::StreamEnd) {
            return Ok(None);
        }
        if explicit && self.scanner.next()? != Token::DocumentStart {
            return self.scanner.fail("expected '<document start>'");
        }
        let empty = explicit
            && next_is!(
                self,
                Token::Version(..)
                    | Token::TagShort(..)
                    | Token::OtherDirective
                    | Token::DocumentStart
                    | Token::DocumentEnd
                    | Token::StreamEnd
            );
        let root = if empty {
            self.empty()
        } else {
            self.node(true, false, None)?
        };
        while next_is!(self, Token::DocumentEnd) {
            self.scanner.next()?;
        }
        self.directives()?;
        if !next_is!(self, Token::StreamEnd) {
            return self.expected("a single document in the stream");
        }
        Ok(Some(root))
    }

    fn directives(&mut self) -> Result<(), Fail> {
        let mut tags = HashMap::new();
        let mut version = false;
        loop {
            if !next_is!(
                self,
                Token::Version(..) | Token::TagShort(..) | Token::OtherDirective
            ) {
                break;
            }
            match self.scanner.next()? {
                Token::Version(..) if version => {
                    return self.scanner.fail("found duplicate YAML directive");
                }
                Token::Version(1, _) => version = true,
                Token::Version(..) => {
                    return self
                        .scanner
                        .fail("found incompatible YAML document (version 1.* is required)");
                }
                Token::TagShort(handle, prefix) => {
                    if tags.contains_key(&handle) {
                        return self.scanner.fail(format!("duplicate tag handle {handle}"));
                    }
                    tags.insert(handle, prefix);
                }
                _ => {}
            }
        }
        for (handle, prefix) in std::mem::take(&mut self.tags) {
            tags.entry(handle).or_insert(prefix);
        }
        self.tags = tags;
        Ok(())
    }

    fn add(&mut self, tag: String, kind: Kind) -> usize {
        self.nodes.push(Node {
            tag,
            kind,
            again: false,
            merged: false,
            changes: 0,
        });
        self.nodes.len() - 1
    }

    fn empty(&mut self) -> usize {
        self.add("null".into(), Kind::Scalar(String::new()))
    }

    fn node(
        &mut self,
        block: bool,
        indentless: bool,
        parent: Option<usize>,
    ) -> Result<usize, Fail> {
        self.open.extend(parent);
        let node = if next_is!(self, Token::Alias(_)) {
            self.alias()?
        } else {
            self.deeper()?;
            let node = self.content(block, indentless)?;
            self.depth -= 1;
            node
        };
        if let Some(parent) = parent {
            self.open.remove(&parent);
        }
        Ok(node)
    }

    fn deeper(&mut self) -> Result<(), Fail> {
        if self.depth > 50 {
            return self.scanner.fail("Nesting Depth exceeded max 50");
        }
        self.depth += 1;
        Ok(())
    }

    fn alias(&mut self) -> Result<usize, Fail> {
        let Token::Alias(name) = self.scanner.next()? else {
            return self.expected("an alias");
        };
        let Some(&node) = self.anchors.get(&name) else {
            return self.scanner.fail(format!("found undefined alias {name}"));
        };
        if !matches!(self.nodes[node].kind, Kind::Scalar(_)) {
            self.aliases += 1;
            if self.aliases > 50 {
                return self
                    .scanner
                    .fail("Number of aliases for non-scalar nodes exceeds the specified max=50");
            }
        }
        if self.open.remove(&node) {
            self.nodes[node].again = true;
        }
        Ok(node)
    }

    fn content(&mut self, block: bool, indentless: bool) -> Result<usize, Fail> {
        let mut anchor = None;
        let mut tag = None;
        for _ in 0..2 {
            if anchor.is_none() && next_is!(self, Token::Anchor(_)) {
                if let Token::Anchor(name) = self.scanner.next()? {
                    anchor = Some(name);
                }
            } else if tag.is_none() && next_is!(self, Token::Tag(..)) {
                if let Token::Tag(handle, suffix) = self.scanner.next()? {
                    tag = Some(self.whole_tag(handle, suffix)?);
                }
            } else {
                break;
            }
        }
        // "!" alone means: work it out from the text, also between quotes.
        let given = tag
            .as_deref()
            .filter(|tag| *tag != "!")
            .map(own_tag)
            .transpose()?;
        let named = anchor.is_some() || tag.is_some();
        let mut collection = |reader: &mut Self, name: &str, kind| {
            let node = reader.add(given.clone().unwrap_or_else(|| name.to_owned()), kind);
            if let Some(anchor) = anchor.take() {
                reader.anchors.insert(anchor, node);
            }
            node
        };
        if indentless && next_is!(self, Token::BlockEntry) {
            let node = collection(self, "seq", Kind::Sequence(Vec::new()));
            self.entries(node, true)?;
            return Ok(node);
        }
        match self.scanner.first()? {
            Token::Scalar { .. } => {
                let Token::Scalar { value, plain } = self.scanner.next()? else {
                    return self.expected("a text");
                };
                let work_out = (plain && tag.is_none()) || tag.as_deref() == Some("!");
                let name = if work_out { looks_like(&value) } else { "str" };
                Ok(collection(self, name, Kind::Scalar(value)))
            }
            Token::FlowSequenceStart => {
                self.scanner.next()?;
                let node = collection(self, "seq", Kind::Sequence(Vec::new()));
                self.flow_sequence(node)?;
                Ok(node)
            }
            Token::FlowMappingStart => {
                self.scanner.next()?;
                let node = collection(self, "map", Kind::Mapping(Vec::new()));
                self.flow_mapping(node)?;
                Ok(node)
            }
            Token::SequenceStart if block => {
                self.scanner.next()?;
                let node = collection(self, "seq", Kind::Sequence(Vec::new()));
                self.entries(node, false)?;
                Ok(node)
            }
            Token::MappingStart if block => {
                self.scanner.next()?;
                let node = collection(self, "map", Kind::Mapping(Vec::new()));
                self.block_mapping(node)?;
                Ok(node)
            }
            _ if named => {
                let name = if tag.as_deref().is_none_or(|tag| tag == "!") {
                    "null"
                } else {
                    "str"
                };
                Ok(collection(self, name, Kind::Scalar(String::new())))
            }
            _ => self.expected("the node content"),
        }
    }

    fn whole_tag(&mut self, handle: Option<String>, suffix: String) -> Result<String, Fail> {
        let Some(handle) = handle else {
            return Ok(suffix);
        };
        match self.tags.get(&handle) {
            Some(prefix) => Ok(format!("{prefix}{suffix}")),
            None => self
                .scanner
                .fail(format!("found undefined tag handle {handle}")),
        }
    }

    fn push(&mut self, node: usize, child: usize) {
        if let Kind::Sequence(children) = &mut self.nodes[node].kind {
            children.push(child);
        }
    }

    fn put(&mut self, node: usize, key: usize, value: usize) {
        if let Kind::Mapping(pairs) = &mut self.nodes[node].kind {
            pairs.push((key, value));
        }
    }

    /// A key was just read: remembers when it takes over the pairs of another.
    fn key_read(&mut self, node: usize, key: usize) {
        if self.nodes[key].tag == "merge" {
            self.nodes[node].merged = true;
        }
    }

    fn entries(&mut self, node: usize, indentless: bool) -> Result<(), Fail> {
        while next_is!(self, Token::BlockEntry) {
            self.scanner.next()?;
            let empty = next_is!(self, Token::BlockEntry | Token::BlockEnd)
                || (indentless && next_is!(self, Token::Key | Token::Value));
            let child = if empty {
                self.empty()
            } else {
                self.node(true, false, Some(node))?
            };
            self.push(node, child);
        }
        if indentless {
            return Ok(());
        }
        if !next_is!(self, Token::BlockEnd) {
            return self.expected("<block end>");
        }
        self.scanner.next()?;
        Ok(())
    }

    fn block_mapping(&mut self, node: usize) -> Result<(), Fail> {
        while next_is!(self, Token::Key) {
            self.scanner.next()?;
            let key = if next_is!(self, Token::Key | Token::Value | Token::BlockEnd) {
                self.empty()
            } else {
                self.node(true, true, Some(node))?
            };
            self.key_read(node, key);
            let value = if next_is!(self, Token::Value) {
                self.scanner.next()?;
                if next_is!(self, Token::Key | Token::Value | Token::BlockEnd) {
                    self.empty()
                } else {
                    self.node(true, true, Some(node))?
                }
            } else if next_is!(self, Token::Scalar { .. }) {
                self.node(true, true, Some(node))?
            } else {
                self.empty()
            };
            self.put(node, key, value);
        }
        if !next_is!(self, Token::BlockEnd) {
            return self.expected("<block end>");
        }
        self.scanner.next()?;
        Ok(())
    }

    fn flow_sequence(&mut self, node: usize) -> Result<(), Fail> {
        let mut first = true;
        while !next_is!(self, Token::FlowSequenceEnd) {
            if !std::mem::take(&mut first) {
                if !next_is!(self, Token::FlowEntry) {
                    return self.expected("',' or ']'");
                }
                self.scanner.next()?;
            }
            if next_is!(self, Token::Key) {
                self.open.insert(node);
                self.deeper()?;
                let child = self.add("map".into(), Kind::Mapping(Vec::new()));
                self.flow_pair(child, |token| {
                    matches!(token, Token::FlowEntry | Token::FlowSequenceEnd)
                })?;
                self.depth -= 1;
                self.open.remove(&node);
                self.push(node, child);
            } else if !next_is!(self, Token::FlowSequenceEnd) {
                let child = self.node(false, false, Some(node))?;
                self.push(node, child);
            } else {
                break;
            }
        }
        self.scanner.next()?;
        Ok(())
    }

    /// A key, already announced by its token, and its value.
    fn flow_pair(&mut self, node: usize, ends: fn(&Token) -> bool) -> Result<(), Fail> {
        self.scanner.next()?;
        let first = self.scanner.first()?;
        let key = if *first == Token::Value || ends(first) {
            self.empty()
        } else {
            self.node(false, false, Some(node))?
        };
        self.key_read(node, key);
        let mut value = None;
        if next_is!(self, Token::Value) {
            self.scanner.next()?;
            if !ends(self.scanner.first()?) {
                value = Some(self.node(false, false, Some(node))?);
            }
        }
        let value = value.unwrap_or_else(|| self.empty());
        self.put(node, key, value);
        Ok(())
    }

    fn flow_mapping(&mut self, node: usize) -> Result<(), Fail> {
        let mut first = true;
        while !next_is!(self, Token::FlowMappingEnd) {
            if !std::mem::take(&mut first) {
                if !next_is!(self, Token::FlowEntry) {
                    return self.expected("',' or '}'");
                }
                self.scanner.next()?;
            }
            if next_is!(self, Token::Key) {
                self.flow_pair(node, |token| {
                    matches!(token, Token::FlowEntry | Token::FlowMappingEnd)
                })?;
            } else if !next_is!(self, Token::FlowMappingEnd) {
                let key = self.node(false, false, Some(node))?;
                self.key_read(node, key);
                let value = self.empty();
                self.put(node, key, value);
            } else {
                break;
            }
        }
        self.scanner.next()?;
        Ok(())
    }
}

/// A tag as we keep it. Java refuses blanks around it.
fn own_tag(tag: &str) -> Result<String, Fail> {
    if tag.trim_matches(|c| c <= ' ').len() != tag.len() {
        return Err(Fail(
            "Tag must not contain leading or trailing spaces.".into(),
        ));
    }
    Ok(tag
        .strip_prefix(YAML)
        .map_or_else(|| format!("!{tag}"), str::to_owned))
}

/// What a text without a tag is.
fn looks_like(text: &str) -> &'static str {
    let length = text.encode_utf16().count();
    match text {
        "yes" | "Yes" | "YES" | "no" | "No" | "NO" | "true" | "True" | "TRUE" | "false"
        | "False" | "FALSE" | "on" | "On" | "ON" | "off" | "Off" | "OFF" => "bool",
        "<<" => "merge",
        "" | "~" | "null" | "Null" | "NULL" | " " => "null",
        "!" | "&" | "*" => "yaml",
        _ if length <= 1024 && number::looks_whole(text) => "int",
        _ if length <= 1024 && number::looks_float(text) => "float",
        _ if length <= 50 && number::date(text, true).is_some() => "timestamp",
        _ => "str",
    }
}

/// Makes the values.
struct Maker {
    nodes: Vec<Node>,
    made: Vec<Option<Yaml>>,
    busy: Vec<bool>,
}

fn wrong<T>(problem: impl Into<String>) -> Result<T, Fail> {
    Err(Fail(problem.into()))
}

impl Maker {
    fn make(&mut self, at: usize) -> Result<Yaml, Fail> {
        if let Some(made) = &self.made[at] {
            return Ok(made.clone());
        }
        if self.busy[at] {
            return wrong("found unconstructable recursive node");
        }
        self.busy[at] = true;
        let Node {
            tag, kind, again, ..
        } = self.nodes[at].clone();
        if again {
            // Whoever is inside gets it before it's finished.
            if !matches!(tag.as_str(), "seq" | "map" | "set") {
                return wrong("found unconstructable recursive node");
            }
            self.made[at] = Some(Yaml::Again(at));
        }
        let value = match (tag.as_str(), &kind) {
            ("null", Kind::Scalar(_)) => Yaml::Null,
            ("bool", Kind::Scalar(text)) => match text.to_lowercase().as_str() {
                "yes" | "true" | "on" => Yaml::Bool(true),
                "no" | "false" | "off" => Yaml::Bool(false),
                _ => Yaml::Null,
            },
            ("int", Kind::Scalar(text)) => number::make_whole(text)
                .ok_or_else(|| Fail(format!("For input string: \"{text}\"")))?,
            ("float", Kind::Scalar(text)) => Yaml::Float(
                number::make_float(text)
                    .ok_or_else(|| Fail(format!("For input string: \"{text}\"")))?,
            ),
            ("binary", Kind::Scalar(text)) => Yaml::Bytes(bytes(text)?.into()),
            ("timestamp", Kind::Scalar(text)) => Yaml::Date(
                number::date(text, false)
                    .ok_or_else(|| Fail(format!("Unexpected timestamp: {text}")))?,
            ),
            ("str", Kind::Scalar(text)) => Yaml::Text(text.as_str().into()),
            ("seq", Kind::Sequence(children)) => Yaml::List(
                children
                    .iter()
                    .map(|child| self.make(*child))
                    .collect::<Result<_, _>>()?,
            ),
            ("map", Kind::Mapping(_)) => {
                self.flatten(at)?;
                let mut pairs: Vec<(Yaml, Yaml)> = Vec::new();
                for (key, value) in self.pairs(at) {
                    let made = self.key(key)?;
                    let value = self.make(value)?;
                    match pairs.iter_mut().find(|pair| pair.0 == made) {
                        Some(pair) => pair.1 = value,
                        None => pairs.push((made, value)),
                    }
                }
                Yaml::Map(pairs.into())
            }
            ("set", Kind::Mapping(_)) => {
                self.flatten(at)?;
                let mut keys = Vec::new();
                for (key, _) in self.pairs(at) {
                    let made = self.key(key)?;
                    if !keys.contains(&made) {
                        keys.push(made);
                    }
                }
                Yaml::Set(keys.into())
            }
            ("omap" | "pairs", Kind::Sequence(children)) => {
                let mut pairs: Vec<(Yaml, Yaml)> = Vec::new();
                for child in children {
                    let Kind::Mapping(one) = self.nodes[*child].kind.clone() else {
                        return wrong("expected a mapping of length 1");
                    };
                    let [(key, value)] = one[..] else {
                        return wrong("expected a single mapping item");
                    };
                    let pair = (self.make(key)?, self.make(value)?);
                    if tag == "omap" {
                        self.check_key(&pair.0)?;
                        if let Some(old) = pairs.iter_mut().find(|old| old.0 == pair.0) {
                            old.1 = pair.1;
                            continue;
                        }
                    }
                    pairs.push(pair);
                }
                match tag.as_str() {
                    "omap" => Yaml::Map(pairs.into()),
                    _ if pairs.is_empty() => Yaml::List([].into()),
                    _ => Yaml::Pairs(pairs.into()),
                }
            }
            _ => {
                return wrong(format!(
                    "could not determine a constructor for the tag {tag}"
                ));
            }
        };
        self.made[at] = Some(value.clone());
        self.busy[at] = false;
        Ok(value)
    }

    fn pairs(&self, at: usize) -> Vec<(usize, usize)> {
        match &self.nodes[at].kind {
            Kind::Mapping(pairs) => pairs.clone(),
            _ => Vec::new(),
        }
    }

    fn set_pairs(&mut self, at: usize, pairs: Vec<(usize, usize)>) {
        self.nodes[at].kind = Kind::Mapping(pairs);
        self.nodes[at].changes += 1;
    }

    fn key(&mut self, at: usize) -> Result<Yaml, Fail> {
        let key = self.make(at)?;
        if self.nodes[at].again {
            return wrong(
                "Recursive key for mapping is detected but it is not configured to be allowed.",
            );
        }
        self.check_key(&key)?;
        Ok(key)
    }

    /// Java never gets to the end of a key that holds itself.
    fn check_key(&self, key: &Yaml) -> Result<(), Fail> {
        match key {
            Yaml::Again(at) if !matches!(self.made[*at], Some(Yaml::Again(_))) => {
                wrong("StackOverflowError")
            }
            Yaml::List(all) | Yaml::Set(all) => all.iter().try_for_each(|one| self.check_key(one)),
            Yaml::Map(pairs) => pairs.iter().try_for_each(|(key, value)| {
                self.check_key(key)?;
                self.check_key(value)
            }),
            _ => Ok(()),
        }
    }

    /// Drops keys that come again later, and takes in the pairs of others (`<<`).
    fn flatten(&mut self, at: usize) -> Result<(), Fail> {
        let pairs = self.pairs(at);
        let mut keep: Vec<Option<(usize, usize)>> = Vec::with_capacity(pairs.len());
        let mut keys: Vec<(Yaml, usize)> = Vec::new();
        for (index, (key, value)) in pairs.into_iter().enumerate() {
            keep.push(Some((key, value)));
            if self.nodes[key].tag == "merge" {
                continue;
            }
            let made = self.key(key)?;
            match keys.iter_mut().find(|old| old.0 == made) {
                Some(old) => keep[std::mem::replace(&mut old.1, index)] = None,
                None => keys.push((made, index)),
            }
        }
        self.set_pairs(at, keep.into_iter().flatten().collect());
        if self.nodes[at].merged {
            let mut values = Vec::new();
            self.merge(at, true, &mut Vec::new(), &mut values)?;
            self.set_pairs(at, values);
        }
        Ok(())
    }

    fn merge(
        &mut self,
        at: usize,
        first: bool,
        keys: &mut Vec<(Yaml, usize)>,
        values: &mut Vec<(usize, usize)>,
    ) -> Result<(), Fail> {
        let mut index = 0;
        let mut changes = self.nodes[at].changes;
        loop {
            let pairs = match &self.nodes[at].kind {
                Kind::Mapping(pairs) => pairs,
                _ => return Ok(()),
            };
            if index == pairs.len() {
                return Ok(());
            }
            // Java notices when a list changes while it is walked through.
            if self.nodes[at].changes != changes {
                return wrong("ConcurrentModificationException");
            }
            let (key, value) = pairs[index];
            if self.nodes[key].tag != "merge" {
                index += 1;
                let made = self.make(key)?;
                self.check_key(&made)?;
                match keys.iter().find(|old| old.0 == made) {
                    None => {
                        values.push((key, value));
                        keys.push((made, values.len() - 1));
                    }
                    Some(old) if first => values[old.1] = (key, value),
                    Some(_) => {}
                }
                continue;
            }
            if let Kind::Mapping(pairs) = &mut self.nodes[at].kind {
                pairs.remove(index);
            }
            self.nodes[at].changes += 1;
            changes = self.nodes[at].changes;
            match self.nodes[value].kind.clone() {
                Kind::Mapping(_) => self.merge(value, false, keys, values)?,
                Kind::Sequence(children) => {
                    for child in children {
                        if !matches!(self.nodes[child].kind, Kind::Mapping(_)) {
                            return wrong("expected a mapping for merging");
                        }
                        self.merge(child, false, keys, values)?;
                    }
                }
                Kind::Scalar(_) => {
                    return wrong("expected a mapping or list of mappings for merging");
                }
            }
        }
    }
}

/// The library's own way of reading Base64.
fn bytes(text: &str) -> Result<Vec<u8>, Fail> {
    let signs: Vec<char> = text
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t'..='\r'))
        .collect();
    if signs.iter().map(|c| c.len_utf16()).sum::<usize>() % 4 != 0 {
        return wrong("Length of Base64 encoded input string is not a multiple of 4.");
    }
    let end = signs.iter().rposition(|c| *c != '=').map_or(0, |at| at + 1);
    let mut made = Vec::new();
    for group in signs[..end].chunks(4) {
        let mut all = 0u32;
        for at in 0..4 {
            let value = match group.get(at) {
                Some(c @ 'A'..='Z') => *c as u32 - 65,
                Some(c @ 'a'..='z') => *c as u32 - 97 + 26,
                Some(c @ '0'..='9') => *c as u32 - 48 + 52,
                Some('+') => 62,
                Some('/') => 63,
                None if at > 1 => 0,
                _ => return wrong("Illegal character in Base64 encoded data."),
            };
            all = (all << 6) | value;
        }
        made.extend_from_slice(&all.to_be_bytes()[1..]);
    }
    made.truncate(end * 3 / 4);
    Ok(made)
}
