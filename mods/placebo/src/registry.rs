//! `DynamicRegistry`: things that come from the data packs' files, by id, with tags of their own.
//!
//! A mod makes one as a `static` and hands it to [`register`]. Its files lie in `data/<namespace>/<the registry's id>/`, its tags in
//! `data/<namespace>/tags/<the registry's id>/`. Everything is read anew when a world opens and at `/reload`.
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex, PoisonError, RwLock},
};

use mod_api::{Identifier, serde_json::Value};

use crate::{gson, json::java_float};

/// What a file may ask about the game while it's read. The world's own things aren't there yet.
pub trait Facts {
    fn item(&self, id: &str) -> bool;
    fn potion(&self, id: &str) -> bool;
    fn effect(&self, id: &str) -> bool;
    /// Whether an item with its components can be made of this (`ItemStackTemplate.CODEC`).
    fn stack(&self, stack: &Value) -> bool;
    /// Whether an item can have these components.
    fn parts(&self, item: &Value, parts: &Value) -> bool;
    /// Whether a recipe can ask for this (`Ingredient.CODEC`).
    fn ingredient(&self, ingredient: &Value) -> bool;
    /// Whether one of Minecraft's lists has it. `None` for a list that isn't known.
    fn registered(&self, list: &str, id: &str) -> Option<bool>;
    /// Whether nothing is in a tag of such a list.
    fn tag_empty(&self, list: &str, tag: &str) -> Option<bool>;
    /// NeoForge's conditions at the top of a file.
    fn allowed(&self, file: &Value, path: &str) -> bool;
    /// Every potion there is.
    fn potions(&self) -> Vec<String>;
}

/// A field of a file. Java reads one that's `null` as if it isn't there (`JsonOps`).
pub(crate) fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key).filter(|field| !field.is_null())
}

/// An id with its namespace.
pub fn full(id: &str) -> String {
    match id.split_once(':') {
        None => format!("minecraft:{id}"),
        Some(("", path)) => format!("minecraft:{path}"),
        Some(_) => id.to_owned(),
    }
}

/// `Codec.INT`: what's behind the dot is dropped, and of a number that's too big the last 32 bits count.
pub(crate) fn whole(number: &Value) -> Option<i32> {
    number
        .as_i64()
        .or(number.as_u64().map(|number| number as i64))
        .map(|number| number as i32)
        .or_else(|| number.as_f64().map(|number| if number.abs() < 1e38 { number as i128 as i32 } else { 0 }))
}

/// `Codec.floatRange`, which finds -0 smaller than 0.
pub(crate) fn within(number: f32, least: f32, most: f32) -> Result<f32, String> {
    if number.total_cmp(&least).is_ge() && number.total_cmp(&most).is_le() {
        Ok(number)
    } else {
        Err(format!("Value must be within range [{};{}]: {}", java_float(least), java_float(most), java_float(number)))
    }
}

/// NeoForge's conditions under the names that Horizon knows, and answered where Horizon can't. NeoForge gave three of them other names,
/// and Horizon leaves a file out when it doesn't know one.
pub fn known_conditions(file: &mut Value, facts: &dyn Facts) {
    fn list(condition: &Value) -> String {
        full(field(condition, "registry").and_then(Value::as_str).unwrap_or("item"))
    }
    fn one(condition: &mut Value, facts: &dyn Facts) {
        let kind = condition["type"].as_str().unwrap_or_default().to_owned();
        let holds = match kind.strip_prefix("neoforge:").unwrap_or(&kind) {
            "always" => Some(true),
            "never" => Some(false),
            "registered" => condition["value"].as_str().and_then(|id| facts.registered(&list(condition), &full(id))),
            "tag_empty" => condition["tag"].as_str().and_then(|tag| facts.tag_empty(&list(condition), &full(tag))),
            // The original only runs with it.
            "mod_loaded" if condition["modid"] == "neoforge" => Some(true),
            "not" => return one(&mut condition["value"], facts),
            "and" | "or" => return all(&mut condition["values"], facts),
            _ => None,
        };
        if let Some(holds) = holds {
            *condition = mod_api::serde_json::json!({ "type": format!("neoforge:{holds}") });
        }
    }
    fn all(conditions: &mut Value, facts: &dyn Facts) {
        conditions.as_array_mut().into_iter().flatten().for_each(|condition| one(condition, facts));
    }
    if let Some(conditions) = file.get_mut("neoforge:conditions") {
        all(conditions, facts);
    }
}

/// For what a server sent: it was all looked at there.
pub struct Trusted;

impl Facts for Trusted {
    fn item(&self, _: &str) -> bool {
        true
    }
    fn potion(&self, _: &str) -> bool {
        true
    }
    fn effect(&self, _: &str) -> bool {
        true
    }
    fn stack(&self, _: &Value) -> bool {
        true
    }
    fn parts(&self, _: &Value, _: &Value) -> bool {
        true
    }
    fn ingredient(&self, _: &Value) -> bool {
        true
    }
    fn registered(&self, _: &str, _: &str) -> Option<bool> {
        Some(true)
    }
    fn tag_empty(&self, _: &str, _: &str) -> Option<bool> {
        Some(false)
    }
    fn allowed(&self, _: &Value, _: &str) -> bool {
        true
    }
    fn potions(&self) -> Vec<String> {
        Vec::new()
    }
}

/// `data/<namespace>/<folder>/<path>.json` and what each pack has there, the pack that wins last: (the pack, the file).
pub type Files = BTreeMap<String, Vec<(String, Vec<u8>)>>;

type Read<T> = fn(&Value, &dyn Facts) -> Result<T, String>;
type Callback<T> = Arc<dyn Fn(&Loaded<T>) + Send + Sync>;

/// What a registry holds.
#[derive(Debug)]
pub struct Loaded<T> {
    /// In the order Java goes through them, which decides what comes out of a random pick.
    entries: Vec<(Identifier, Arc<T>)>,
    places: HashMap<Identifier, usize>,
    /// The files, for the players.
    sources: Vec<Value>,
    tags: BTreeMap<Identifier, Vec<Identifier>>,
}

impl<T> Default for Loaded<T> {
    fn default() -> Self {
        Self { entries: Vec::new(), places: HashMap::new(), sources: Vec::new(), tags: BTreeMap::new() }
    }
}

/// Things put into a `HashMap` one after the other, in the order it gives them back.
fn hash_order<T>(things: &mut [T], id: impl Fn(&T) -> &Identifier) {
    let mut table = 16;
    while things.len() * 4 > table * 3 {
        table *= 2;
    }
    things.sort_by_key(|thing| {
        let hash = id(thing).hash_code() as u32;
        (hash ^ (hash >> 16)) as usize & (table - 1)
    });
}

impl<T> Loaded<T> {
    /// `entries` in the order they are found.
    fn of(mut entries: Vec<(Identifier, Arc<T>, Value)>) -> Self {
        hash_order(&mut entries, |(id, ..)| id);
        let mut loaded = Self::default();
        for (id, value, source) in entries {
            loaded.places.insert(id.clone(), loaded.entries.len());
            loaded.entries.push((id, value));
            loaded.sources.push(source);
        }
        loaded
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: &Identifier) -> Option<&Arc<T>> {
        self.places.get(id).map(|place| &self.entries[*place].1)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Identifier, &Arc<T>)> {
        self.entries.iter().map(|(id, value)| (id, value))
    }

    /// The ids in a tag, also those of things that aren't there any more. `None` for a tag that isn't there.
    pub fn tag(&self, tag: &Identifier) -> Option<&[Identifier]> {
        self.tags.get(tag).map(Vec::as_slice)
    }

    pub fn tags(&self) -> impl Iterator<Item = (&Identifier, &[Identifier])> {
        self.tags.iter().map(|(tag, ids)| (tag, ids.as_slice()))
    }
}

/// `DynamicHolderSet`: a tag, or some ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Set {
    Tag(Identifier),
    Ids(Vec<Identifier>),
}

impl Set {
    /// `"#namespace:tag"` or a list of ids.
    pub fn read(value: &Value) -> Result<Self, String> {
        let id = |text: &str| Identifier::parse(text).map_err(|error| format!("Not a valid resource location: {text} {error}"));
        match value {
            Value::String(text) => match text.strip_prefix('#') {
                Some(tag) => id(tag).map(Self::Tag),
                None => Err(format!("Not a tag reference (must start with '#'): {text}")),
            },
            Value::Array(ids) => ids
                .iter()
                .map(|one| id(one.as_str().ok_or_else(|| format!("Not a string: {one}"))?))
                .collect::<Result<_, _>>()
                .map(Self::Ids),
            _ => Err(format!("Not a list: {value}")),
        }
    }

    pub fn ids<'a, T>(&'a self, loaded: &'a Loaded<T>) -> &'a [Identifier] {
        match self {
            Self::Tag(tag) => loaded.tag(tag).unwrap_or_default(),
            Self::Ids(ids) => ids,
        }
    }

    pub fn contains<T>(&self, loaded: &Loaded<T>, id: &Identifier) -> bool {
        self.ids(loaded).contains(id)
    }
}

/// `DynamicHolder`: an id in a registry, whatever is there now.
pub struct Holder<T: 'static> {
    registry: &'static Registry<T>,
    id: Identifier,
}

impl<T> Clone for Holder<T> {
    fn clone(&self) -> Self {
        Self { registry: self.registry, id: self.id.clone() }
    }
}

impl<T> PartialEq for Holder<T> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.registry, other.registry) && self.id == other.id
    }
}

impl<T> std::fmt::Debug for Holder<T> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "DynamicHolder{{{} / {}}}", self.registry.id, self.id)
    }
}

impl<T: Send + Sync> Holder<T> {
    pub fn id(&self) -> &Identifier {
        &self.id
    }

    pub fn get(&self) -> Option<Arc<T>> {
        self.registry.now().get(&self.id).cloned()
    }

    pub fn is_in(&self, tag: &Identifier) -> bool {
        self.registry.now().tag(tag).is_some_and(|ids| ids.contains(&self.id))
    }
}

pub struct Registry<T: 'static> {
    pub id: &'static str,
    read: Read<T>,
    check: fn(&T) -> Result<(), String>,
    synced: bool,
    now: RwLock<Option<Arc<Loaded<T>>>>,
    next: Mutex<Option<Loaded<T>>>,
    received: Mutex<Option<Received>>,
    callbacks: RwLock<Vec<Callback<T>>>,
}

/// What a server sent so far.
#[derive(Default)]
struct Received {
    entries: Vec<(Identifier, Value)>,
    tags: BTreeMap<Identifier, Vec<Identifier>>,
}

impl<T: Send + Sync> Registry<T> {
    /// `id` is `namespace:path`, and `read` makes a thing of a file.
    pub const fn new(id: &'static str, read: Read<T>) -> Self {
        Self {
            id,
            read,
            check: |_| Ok(()),
            synced: false,
            now: RwLock::new(None),
            next: Mutex::new(None),
            received: Mutex::new(None),
            callbacks: RwLock::new(Vec::new()),
        }
    }

    /// The players' own games get to know everything in it too.
    pub const fn synced(mut self) -> Self {
        self.synced = true;
        self
    }

    /// `validateItem`: what's read must also be right.
    pub const fn checked(mut self, check: fn(&T) -> Result<(), String>) -> Self {
        self.check = check;
        self
    }

    /// Everything as it is now. Keep it for as long as things have to fit together.
    pub fn now(&self) -> Arc<Loaded<T>> {
        self.now.read().unwrap_or_else(PoisonError::into_inner).clone().unwrap_or_default()
    }

    pub fn holder(&'static self, id: Identifier) -> Holder<T> {
        Holder { registry: self, id }
    }

    /// Called with everything, each time it was read anew (`RegistryCallback.onReload`).
    pub fn on_reload(&self, callback: impl Fn(&Loaded<T>) + Send + Sync + 'static) {
        self.callbacks.write().unwrap_or_else(PoisonError::into_inner).push(Arc::new(callback));
    }

    /// What was read just now and isn't in use yet.
    pub(crate) fn with_next<R>(&self, look: impl FnOnce(&Loaded<T>) -> R) -> Option<R> {
        self.next.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(look)
    }

    fn folder(&self) -> String {
        self.id.replacen(':', "/", 1)
    }

    fn set(&self, loaded: Loaded<T>) {
        log::info!("Registered {} {}.", loaded.len(), self.id);
        let loaded = Arc::new(loaded);
        *self.now.write().unwrap_or_else(PoisonError::into_inner) = Some(loaded.clone());
        let callbacks = self.callbacks.read().unwrap_or_else(PoisonError::into_inner).clone();
        callbacks.iter().for_each(|callback| callback(&loaded));
    }

    fn one(&self, id: &Identifier, path: &str, file: &[u8], facts: &dyn Facts) -> Option<(Arc<T>, Value)> {
        let file = match gson::read(&String::from_utf8_lossy(file)) {
            Ok(file) => file,
            Err(error) => {
                let path = path.strip_prefix("data/").unwrap_or(path).replacen('/', ":", 1);
                log::error!("Couldn't parse data file '{id}' from '{path}': {error}");
                return None;
            }
        };
        if file.as_object().is_some_and(mod_api::serde_json::Map::is_empty) {
            log::error!("Ignoring {} item with id {id} as it is empty.  Please switch to a condition-false json instead of an empty one.", self.id);
            return None;
        }
        let read = if !file.is_object() {
            Err(format!("Not a JSON Object: {file}"))
        } else if !facts.allowed(&file, path) {
            return None;
        } else {
            (self.read)(&file, facts).and_then(|value| (self.check)(&value).map(|()| value))
        };
        match read {
            Ok(value) => Some((Arc::new(value), file)),
            Err(error) => {
                log::error!("Failed parsing {} file {id}.", self.id);
                log::error!("Underlying Exception: {error}");
                None
            }
        }
    }
}

/// The id of `data/<namespace>/<folder>/<path>.json`.
fn id_of(path: &str, folder: &str) -> Option<Identifier> {
    let (namespace, path) = path.strip_prefix("data/")?.split_once('/')?;
    let path = path.strip_prefix(folder)?.strip_prefix('/')?.strip_suffix(".json")?;
    Identifier::from_parts(namespace, path).ok()
}

/// A file's id, its place, and what each pack has there.
type Found<'a> = (Identifier, &'a str, &'a [(String, Vec<u8>)]);

/// The files of `folder` in the order Java finds them.
fn found<'a>(files: &'a Files, folder: &str) -> Vec<Found<'a>> {
    let mut found: Vec<_> = files.iter().filter_map(|(path, packs)| Some((id_of(path, folder)?, path.as_str(), packs.as_slice()))).collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    hash_order(&mut found, |(id, ..)| id);
    found
}

/// One line of a tag.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    id: Identifier,
    tag: bool,
    required: bool,
    remove: bool,
    pack: String,
}

impl std::fmt::Display for Line {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sign = |yes, sign| if yes { sign } else { "" };
        write!(out, "{}{}{}{} (from {})", if self.remove { "-" } else { "+" }, sign(self.tag, "#"), self.id, sign(!self.required, "?"), self.pack)
    }
}

impl Line {
    /// `TagEntry.CODEC`: an id, or `{id, required}`.
    fn read(value: &Value, remove: bool, pack: &str) -> Result<Self, String> {
        let (text, required) = match value {
            Value::Object(fields) => {
                let required = match fields.get("required").filter(|required| !required.is_null()) {
                    None => true,
                    Some(required) => required.as_bool().ok_or_else(|| format!("Not a boolean: {required}"))?,
                };
                (fields.get("id").unwrap_or(&Value::Null), required)
            }
            other => (other, true),
        };
        let text = text.as_str().ok_or_else(|| format!("Not a string: {text}"))?;
        let (tag, name) = text.strip_prefix('#').map_or((false, text), |name| (true, name));
        let id = Identifier::parse(name).map_err(|error| format!("Not a valid resource location: {name} {error}"))?;
        Ok(Self { id, tag, required, remove, pack: pack.to_owned() })
    }
}

/// `TagFile.CODEC`: whether it starts anew, and its lines.
fn tag_file(file: &[u8], pack: &str) -> Result<(bool, Vec<Line>), String> {
    let file = gson::read(&String::from_utf8_lossy(file))?;
    let list = |key: &str, remove: bool| match field(&file, key) {
        None if remove => Ok(Vec::new()),
        None => Err(format!("No key {key} in {file}")),
        Some(Value::Array(list)) => list.iter().map(|line| Line::read(line, remove, pack)).collect(),
        Some(other) => Err(format!("Not a list: {other}")),
    };
    let replace = match field(&file, "replace") {
        None => false,
        Some(replace) => replace.as_bool().ok_or_else(|| format!("Not a boolean: {replace}"))?,
    };
    let mut lines = list("values", false)?;
    lines.extend(list("remove", true)?);
    Ok((replace, lines))
}

fn tags_of<T>(loaded: &Loaded<T>, files: &Files, folder: &str) -> BTreeMap<Identifier, Vec<Identifier>> {
    let mut order = Vec::new();
    let mut raw: HashMap<Identifier, Vec<Line>> = HashMap::new();
    for (id, path, packs) in found(files, folder) {
        for (pack, file) in packs {
            match tag_file(file, pack) {
                Ok((replace, lines)) => {
                    let all = raw.entry(id.clone()).or_default();
                    if replace {
                        all.clear();
                    }
                    all.extend(lines);
                }
                Err(error) => {
                    let place = path.strip_prefix("data/").unwrap_or(path).replacen('/', ":", 1);
                    log::error!("Couldn't read tag list {id} from {place} in pack {pack}: {error}");
                }
            }
        }
        if raw.contains_key(&id) {
            order.push(id);
        }
    }
    let mut resolved = BTreeMap::new();
    let mut seen = HashSet::new();
    for id in &order {
        resolve(id, loaded, &raw, &mut seen, &mut resolved, folder);
    }
    resolved
}

/// `DependencySorter`: the tags a tag names come first.
fn resolve<T>(
    id: &Identifier,
    loaded: &Loaded<T>,
    raw: &HashMap<Identifier, Vec<Line>>,
    seen: &mut HashSet<Identifier>,
    resolved: &mut BTreeMap<Identifier, Vec<Identifier>>,
    folder: &str,
) {
    let Some(lines) = raw.get(id) else { return };
    if !seen.insert(id.clone()) {
        return;
    }
    for required in [true, false] {
        for line in lines.iter().filter(|line| line.tag && line.required == required) {
            resolve(&line.id, loaded, raw, seen, resolved, folder);
        }
    }
    let (mut values, mut missing): (Vec<Identifier>, Vec<String>) = (Vec::new(), Vec::new());
    for line in lines {
        let named = match line.tag {
            true => resolved.get(&line.id).cloned(),
            false if line.remove || loaded.get(&line.id).is_some() => Some(vec![line.id.clone()]),
            false => None,
        };
        match named {
            Some(ids) if line.remove => values.retain(|id| !ids.contains(id)),
            Some(ids) => {
                for id in ids {
                    if !values.contains(&id) {
                        values.push(id);
                    }
                }
            }
            None if line.remove || !line.required => {}
            None => missing.push(line.to_string()),
        }
    }
    if !missing.is_empty() {
        log::error!("Couldn't load tag {folder}/{id} due to missing references: [{}]", missing.join(", "));
    }
    resolved.insert(id.clone(), values);
}

/// The things, and what each tag holds.
pub type Sent = (Vec<(Identifier, Value)>, Vec<(Identifier, Vec<Identifier>)>);

/// Any registry, whatever is in it.
pub trait Reads: Send + Sync {
    fn id(&self) -> &'static str;
    fn is_synced(&self) -> bool;
    fn folders(&self) -> [String; 2];
    /// Reads everything, without using it yet.
    fn stage(&self, files: &Files, facts: &dyn Facts);
    /// From now on what was read last counts.
    fn publish(&self);
    /// For a player: the things and the tags.
    fn send(&self) -> Sent;
    fn receive_start(&self);
    fn receive_entry(&self, id: Identifier, value: Value);
    fn receive_tags(&self, tags: Vec<(Identifier, Vec<Identifier>)>);
    fn receive_end(&self);
}

impl<T: Send + Sync> Reads for Registry<T> {
    fn id(&self) -> &'static str {
        self.id
    }

    fn is_synced(&self) -> bool {
        self.synced
    }

    fn folders(&self) -> [String; 2] {
        [self.folder(), format!("tags/{}", self.folder())]
    }

    fn stage(&self, files: &Files, facts: &dyn Facts) {
        let [things, tags] = self.folders();
        let entries = found(files, &things)
            .into_iter()
            .filter_map(|(id, path, packs)| {
                let (value, source) = self.one(&id, path, &packs.last()?.1, facts)?;
                Some((id, value, source))
            })
            .collect();
        let mut loaded = Loaded::of(entries);
        loaded.tags = tags_of(&loaded, files, &tags);
        *self.next.lock().unwrap_or_else(PoisonError::into_inner) = Some(loaded);
    }

    fn publish(&self) {
        let Some(loaded) = self.next.lock().unwrap_or_else(PoisonError::into_inner).take() else {
            return;
        };
        let tags = loaded.tags.len();
        self.set(loaded);
        if tags > 0 {
            log::info!("Loaded {tags} tags for {}.", self.id);
        }
    }

    fn send(&self) -> Sent {
        let now = self.now();
        let entries = now.entries.iter().zip(&now.sources).map(|((id, _), source)| (id.clone(), source.clone())).collect();
        (entries, now.tags.clone().into_iter().collect())
    }

    fn receive_start(&self) {
        *self.received.lock().unwrap_or_else(PoisonError::into_inner) = Some(Received::default());
    }

    fn receive_entry(&self, id: Identifier, value: Value) {
        if let Some(received) = &mut *self.received.lock().unwrap_or_else(PoisonError::into_inner) {
            received.entries.push((id, value));
        }
    }

    fn receive_tags(&self, tags: Vec<(Identifier, Vec<Identifier>)>) {
        if let Some(received) = &mut *self.received.lock().unwrap_or_else(PoisonError::into_inner) {
            received.tags.extend(tags);
        }
    }

    fn receive_end(&self) {
        let Some(received) = self.received.lock().unwrap_or_else(PoisonError::into_inner).take() else {
            return;
        };
        let read = |(id, source): (Identifier, Value)| match (self.read)(&source, &Trusted) {
            Ok(value) => Some((id, Arc::new(value), source)),
            Err(error) => {
                log::error!("Failed parsing {} {id} of the server: {error}", self.id);
                None
            }
        };
        let mut loaded = Loaded::of(received.entries.into_iter().filter_map(read).collect());
        loaded.tags = received.tags;
        self.set(loaded);
    }
}

static ALL: RwLock<Vec<&'static dyn Reads>> = RwLock::new(Vec::new());

/// `registerToBus`. In a mod's `register`.
///
/// # Panics
/// When there's a registry with this id already, as in Java.
pub fn register(registry: &'static dyn Reads) {
    let mut all = ALL.write().unwrap_or_else(PoisonError::into_inner);
    assert!(
        all.iter().all(|one| one.id() != registry.id()),
        "Attempted to construct two DynamicRegistry instances with the same id: {}",
        registry.id()
    );
    all.push(registry);
}

pub fn all() -> Vec<&'static dyn Reads> {
    ALL.read().unwrap_or_else(PoisonError::into_inner).clone()
}

pub fn by_id(id: &str) -> Option<&'static dyn Reads> {
    all().into_iter().find(|one| one.id() == id)
}

/// The folders of all registries in a data pack.
pub fn folders() -> Vec<String> {
    all().iter().flat_map(|one| one.folders()).collect()
}

/// The game's files for a world that opens or is read anew.
pub fn stage(files: &Files, facts: &dyn Facts) {
    crate::mixes::potions(facts.potions());
    all().iter().for_each(|one| one.stage(files, facts));
}

pub fn publish() {
    all().iter().for_each(|one| one.publish());
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
