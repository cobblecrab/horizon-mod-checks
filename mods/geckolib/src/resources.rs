//! Finds and keeps the models and animations of all mods: `cache/GeckoLibResources` and its two caches.
use crate::animation::Animation;
use crate::animation_file::{self, Animations};
use crate::json::Json;
use crate::math::MathParser;
use crate::model::Model;
use crate::model_file;
use crate::said::say;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, RwLock};

/// `namespace:path`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id {
    pub namespace: String,
    pub path: String,
}

impl Id {
    pub fn new(namespace: &str, path: &str) -> Self {
        Self { namespace: namespace.to_owned(), path: path.to_owned() }
    }
    /// `Identifier.parse`: without a namespace it's Minecraft's.
    pub fn parse(text: &str) -> Option<Self> {
        let (namespace, path) = text.split_once(':').unwrap_or(("", text));
        let fine = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.".contains(c);
        let ok = namespace.chars().all(fine) && path.chars().all(|c| fine(c) || c == '/');
        ok.then(|| Self::new(if namespace.is_empty() { "minecraft" } else { namespace }, path))
    }
    pub fn with_path(&self, path: &str) -> Self {
        Self::new(&self.namespace, path)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace, self.path)
    }
}

pub const MODELS_FOLDER: &str = "geckolib/models";
pub const ANIMATIONS_FOLDER: &str = "geckolib/animations";

/// Everything that was read from the resource packs.
#[derive(Default)]
pub struct Resources {
    models: HashMap<Id, Arc<Model>>,
    animations: HashMap<Id, Animations>,
}

/// The name a file goes by: `geckolib/models/block/x.geo.json` is `block/x`.
pub fn strip_prefix_and_suffix(id: &Id) -> Id {
    let mut path = id.path.as_str();
    if let Some(rest) = path.strip_prefix("geckolib/") {
        path = rest.strip_prefix("animations/").or_else(|| rest.strip_prefix("models/")).unwrap_or(rest);
    }
    if let Some(rest) = path.strip_suffix(".json") {
        path = [".geo", ".animations", ".animation"].iter().find_map(|end| rest.strip_suffix(end)).unwrap_or(rest);
    }
    id.with_path(path)
}

impl Resources {
    /// Reads the files. A file with a mistake is named in the log and left out. Two files that go by one name are an error, and the
    /// game keeps what it had.
    pub fn load(
        models: impl IntoIterator<Item = (Id, Vec<u8>)>,
        animations: impl IntoIterator<Item = (Id, Vec<u8>)>,
    ) -> Result<Self, String> {
        let mut out = Self::default();
        for (id, bytes) in models {
            let read = parse(&bytes).and_then(|json| {
                if id.path.ends_with(".animation.json") {
                    return Err(format!("Found animation file found in models folder! '{id}'"));
                }
                model_file::read(&id, &json)
            });
            match read {
                Ok(model) => {
                    let name = strip_prefix_and_suffix(&id);
                    if out.models.insert(name.clone(), Arc::new(model)).is_some() {
                        return Err(format!("Duplicate key {name}"));
                    }
                }
                Err(error) => say!("Error loading resource: {id}: {error}"),
            }
        }
        for (id, bytes) in animations {
            let read = parse(&bytes).and_then(|json| {
                if id.path.ends_with(".geo.json") {
                    return Err(format!("Found model file in animations folder! '{id}'"));
                }
                animation_file::read(&json, MathParser::folding())
            });
            match read {
                Ok((good, bad)) => {
                    for (name, error) in bad {
                        say!("Unable to bake Actor Animation '{name}' in animation json: {id}: {error}");
                    }
                    let name = strip_prefix_and_suffix(&id);
                    if out.animations.insert(name.clone(), good).is_some() {
                        return Err(format!("Duplicate key {name}"));
                    }
                }
                Err(error) => say!("Error loading resource: {id}: {error}"),
            }
        }
        Ok(out)
    }

    pub fn with_animations_of(self, other: Self) -> Self {
        Self { models: self.models, animations: other.animations }
    }

    pub fn counts(&self) -> (usize, usize) {
        (self.models.len(), self.animations.len())
    }

    /// `BakedModelCache.getModel`. `None` when there is no such model.
    pub fn model(&self, id: &Id) -> Option<Arc<Model>> {
        if let Some(model) = self.models.get(id) {
            return Some(model.clone());
        }
        let mut path = id.path.as_str();
        path = path.strip_prefix("geckolib/").unwrap_or(path);
        path = path.strip_prefix("models/").unwrap_or(path);
        path = path.strip_suffix(".json").unwrap_or(path);
        path = path.strip_suffix(".geo").unwrap_or(path);
        if path != id.path {
            let short = id.with_path(path);
            once(format!("Superfluous prefix or suffix found in model resource path: '{id}'. Should be '{short}'"));
            if let Some(model) = self.models.get(&short) {
                return Some(model.clone());
            }
        }
        once(format!("Unable to find model: {id}"));
        None
    }

    /// `BakedAnimationCache.getAnimation`: looks in the file, then in each of the others.
    pub fn animation(&self, file: &Id, fallbacks: &[Id], name: &str) -> Option<Arc<Animation>> {
        let mut file = file.clone();
        let mut found = None;
        for id in std::iter::once(file.clone()).chain(fallbacks.iter().cloned()) {
            found = self.animations.get(&id);
            if found.is_none() {
                let mut path = id.path.as_str();
                path = path.strip_prefix("geckolib/").unwrap_or(path);
                path = path.strip_prefix("animations/").unwrap_or(path);
                path = path.strip_suffix(".json").unwrap_or(path);
                // The original takes one letter too few off, so such a name is never found: `x.animations` becomes `x.`.
                if path.ends_with(".animations") {
                    path = &path[..path.len() - 10];
                }
                if path != id.path {
                    let short = id.with_path(path);
                    once(format!("Superfluous prefix or suffix found in animation resource path: '{id}'. Should be '{short}'"));
                    found = self.animations.get(&short);
                    file = short;
                }
            }
            if let Some(animation) = found.and_then(|all| all.get(name)) {
                return Some(animation.clone());
            }
        }
        once(match found {
            None => format!("Unable to find animation file '{file}'"),
            Some(_) => format!("Unable to find animation: '{name}' in animation file '{file}'"),
        });
        None
    }
}

fn parse(bytes: &[u8]) -> Result<Json, String> {
    let json = Json::parse(&String::from_utf8_lossy(bytes))?;
    json.object()?;
    Ok(json)
}

/// Says it the first time only.
pub fn once(text: String) {
    static SAID: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
    if SAID.lock().unwrap_or_else(PoisonError::into_inner).insert(text.clone()) {
        say!("{text}");
    }
}

static CURRENT: LazyLock<RwLock<Arc<Resources>>> = LazyLock::new(RwLock::default);

/// What is loaded now.
pub fn current() -> Arc<Resources> {
    CURRENT.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// From now on, this is what is loaded.
pub fn replace(resources: Resources) {
    let (models, animations) = resources.counts();
    say!("Loaded {models} models and {animations} animations from resources");
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(resources);
}
