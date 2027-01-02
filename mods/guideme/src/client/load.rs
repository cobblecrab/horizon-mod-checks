//! Reads the guides from the game's files, `GuideReloadListener`: which guides there are, and the pages of each.
use crate::color::{Color, hex_to_rgb};
use crate::engine;
use crate::guides::{Guide, ItemSettings, Page, language_of, translated};
use crate::lenient;
use crate::page::game::Files;
use crate::page::ids;
use crate::writers::{Languages, Options, Pages, Sources};
use mod_api::serde_json::{Map, Value};
use mod_api::{ClientHost, Identifier, PackType, Text};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// `GuideRegistry` and what the pages need to be found.
#[derive(Clone, Debug, Default)]
pub struct Guides {
    /// Sorted by name. The original has them in another order at each start.
    pub all: BTreeMap<Arc<str>, Arc<Guide>>,
    /// The language of the player, `LangUtil.getCurrentLanguage`.
    pub language: String,
    /// `ignoreTranslatedGuides`.
    pub ignore_translated: bool,
    /// The guides with pages in a folder of somebody who writes them.
    pub live: BTreeMap<Arc<str>, Live>,
}

#[derive(Clone, Debug)]
pub struct Live {
    pub sources: Arc<Sources>,
    /// The pages in the game's files, and those in the folder, which go before them.
    packed: Pages,
    pub own: Pages,
}

impl Live {
    fn pages(&self) -> Pages {
        let mut pages = self.packed.clone();
        pages.extend(self.own.clone());
        pages
    }
}

/// `LangUtil.getCurrentLanguage`.
pub fn current_language(host: &dyn ClientHost) -> String {
    engine::ask(host, |engine| engine.language())
        .unwrap_or_else(|| "en_us".to_owned())
        .to_lowercase()
}

/// The pages that changed, of each guide.
pub type Changed = HashMap<Arc<str>, HashSet<String>>;

impl Guides {
    /// Reads everything. `made` are the guides that other mods made with code. A guide in the files goes before one of those.
    pub fn read(
        host: &dyn ClientHost,
        made: &BTreeMap<Arc<str>, Guide>,
        ignore_translated: bool,
        options: &Options,
    ) -> Guides {
        let language = current_language(host);
        let languages = engine::ask(host, |engine| engine.languages()).unwrap_or_default();
        let mut found = in_files(host);
        say!(
            "[guideme] Data driven guides: [{}]",
            names(found.keys().map(|id| &**id))
        );
        let twice: Vec<&str> = made
            .keys()
            .filter(|id| found.contains_key(*id))
            .map(|id| &**id)
            .collect();
        if !twice.is_empty() {
            say!(
                "[guideme] The following guides are overridden in resource packs: [{}]",
                twice.join(", ")
            );
        }
        for (id, guide) in made {
            found.entry(id.clone()).or_insert_with(|| guide.clone());
        }
        let wanted = (!ignore_translated).then_some(language.as_str());
        let (mut all, mut live) = (BTreeMap::new(), BTreeMap::new());
        for (id, mut guide) in found {
            let mut pages = pages(host, &guide, wanted, &languages);
            if let Some((folder, namespace)) = options.sources(&id) {
                let is_mod = host.loaded_mod_ids().contains(&namespace);
                match Sources::watch(folder, namespace, is_mod) {
                    Ok(sources) => {
                        let default = &guide.default_language;
                        let own = sources.all(Languages {
                            all: &languages,
                            now: &language,
                            default,
                        });
                        let one = Live {
                            sources,
                            packed: pages,
                            own,
                        };
                        pages = one.pages();
                        live.insert(id.clone(), one);
                    }
                    Err(why) => say!("[guideme] {why}"),
                }
            }
            fill(host, &mut guide, pages);
            all.insert(id, Arc::new(guide));
        }
        Guides {
            all,
            language,
            ignore_translated,
            live,
        }
    }

    /// `MutableGuide.tick`: the guides as they are now, and which pages of which guide changed. None when nothing did.
    pub fn changed(&self, host: &dyn ClientHost) -> Option<(Guides, Changed)> {
        let mut new: Option<Guides> = None;
        let mut changed = HashMap::new();
        for (id, one) in &self.live {
            if !one.sources.is_changed() {
                continue;
            }
            let Some(guide) = self.all.get(id) else {
                continue;
            };
            let languages = engine::ask(host, |engine| engine.languages()).unwrap_or_default();
            let languages = Languages {
                all: &languages,
                now: &self.language,
                default: &guide.default_language,
            };
            let mut one = one.clone();
            let pages = one.sources.changed(&mut one.own, languages);
            if pages.is_empty() {
                continue;
            }
            let mut guide = Guide::clone(guide);
            fill(host, &mut guide, one.pages());
            let new = new.get_or_insert_with(|| self.clone());
            new.all.insert(id.clone(), Arc::new(guide));
            new.live.insert(id.clone(), one);
            changed.insert(id.clone(), pages);
        }
        Some((new?, changed))
    }

    pub fn get(&self, id: &str) -> Option<&Arc<Guide>> {
        self.all.get(id)
    }

    /// The pictures and structures beside the pages of a guide.
    pub fn files<'a>(&'a self, host: &'a dyn ClientHost, guide: &'a Guide) -> Beside<'a> {
        Beside {
            host,
            guide,
            sources: self.live.get(&guide.id).map(|live| &*live.sources),
            language: (!self.ignore_translated && self.language != guide.default_language)
                .then_some(&self.language),
        }
    }
}

fn fill(host: &dyn ClientHost, guide: &mut Guide, pages: Pages) {
    let is_item = |id: &str| Identifier::parse(id).is_ok_and(|id| host.item_key(&id).is_some());
    for wrong in guide.set_pages(pages, &is_item) {
        say!("[guideme] {wrong}");
    }
}

fn names<'a>(all: impl Iterator<Item = &'a str>) -> String {
    all.collect::<Vec<_>>().join(", ")
}

/// `MutableGuide.loadAsset`.
pub struct Beside<'a> {
    host: &'a dyn ClientHost,
    guide: &'a Guide,
    sources: Option<&'a Sources>,
    /// The language whose own files go first.
    language: Option<&'a str>,
}

/// Where a file beside the pages is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    /// Its name among all files of the game.
    Game(Identifier),
    /// In the folder of somebody who writes the guide.
    Folder,
}

impl Beside<'_> {
    /// In the player's language when it is there.
    pub fn found(&self, id: &str) -> Option<(Where, Vec<u8>)> {
        let own = self.language.map(|language| translated(id, language));
        own.iter().map(String::as_str).chain([id]).find_map(|id| {
            match self.sources.map_or(Ok(None), |sources| sources.file(id)) {
                Ok(None) => {}
                Ok(Some(bytes)) => return Some((Where::Folder, bytes)),
                Err(why) => {
                    say!("[guideme] {why}");
                    return None;
                }
            }
            let file = file_of(&self.guide.folder, id)?;
            let bytes = self.host.resource(PackType::ClientResources, &file)?;
            Some((Where::Game(file), bytes))
        })
    }
}

impl Files for Beside<'_> {
    fn file(&self, id: &str) -> Option<Vec<u8>> {
        self.found(id).map(|(_, bytes)| bytes)
    }
}

fn file_of(folder: &str, id: &str) -> Option<Identifier> {
    Identifier::parse(&format!(
        "{}:{folder}/{}",
        ids::namespace(id),
        ids::path(id)
    ))
    .ok()
}

/// `loadPages`: every page once, in the player's language when it is there.
fn pages(
    host: &dyn ClientHost,
    guide: &Guide,
    language: Option<&str>,
    languages: &HashSet<String>,
) -> BTreeMap<Arc<str>, Arc<Page>> {
    let files = host.list_resources(PackType::ClientResources, &guide.folder, ".md");
    let from = guide.folder.len() + 1;
    let page_of =
        |file: &Identifier| Some(format!("{}:{}", file.namespace(), file.path().get(from..)?));
    let there: HashMap<String, &Identifier> = files
        .iter()
        .filter_map(|file| Some((page_of(file)?, file)))
        .collect();
    let mut chosen: Vec<(&String, &Identifier, &str)> = Vec::new();
    for (page, file) in &there {
        if language_of(page, languages).is_some() {
            continue;
        }
        let own = language
            .and_then(|language| Some((*there.get(&translated(page, language))?, language)));
        let (file, language) = own.unwrap_or((file, &guide.default_language));
        chosen.push((page, file, language));
    }
    chosen.sort_unstable();
    let asked: Vec<String> = chosen.iter().map(|(_, file, _)| file.to_string()).collect();
    let packs = engine::ask(host, move |engine| engine.packs(&asked)).unwrap_or_default();
    let mut texts = Vec::with_capacity(chosen.len());
    for (index, (page, file, language)) in chosen.into_iter().enumerate() {
        let pack = packs
            .get(index)
            .cloned()
            .unwrap_or_else(|| file.namespace().to_owned());
        match host.resource(PackType::ClientResources, file) {
            Some(bytes) => texts.push((page, language, pack, bytes)),
            None => say!("[guideme] Failed to load guidebook page {page} from pack {pack}"),
        }
    }
    let read = |(page, language, pack, bytes): &(&String, &str, String, Vec<u8>)| {
        let (page, wrong) = Page::read(pack, language, page, &String::from_utf8_lossy(bytes));
        (page.id.clone(), Arc::new(page), wrong)
    };
    // The pages don't need each other, so all cores of the computer read them.
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    let part = texts.len().div_ceil(cores).max(8);
    let all: Vec<(Arc<str>, Arc<Page>, Vec<String>)> = std::thread::scope(|scope| {
        let parts: Vec<_> = texts
            .chunks(part)
            .map(|part| scope.spawn(move || part.iter().map(read).collect::<Vec<_>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_default())
            .collect()
    });
    all.into_iter()
        .map(|(id, page, wrong)| {
            wrong
                .iter()
                .for_each(|wrong| say!("[guideme] {wrong}"));
            (id, page)
        })
        .collect()
}

/// `loadDataDrivenGuides`: the guides that are only files, `guideme_guides/<name>.json`.
fn in_files(host: &dyn ClientHost) -> BTreeMap<Arc<str>, Guide> {
    const FOLDER: &str = "guideme_guides";
    let mut found = BTreeMap::new();
    for file in host.list_resources(PackType::ClientResources, FOLDER, ".json") {
        let Some(name) = file
            .path()
            .get(FOLDER.len() + 1..)
            .and_then(|name| name.strip_suffix(".json"))
        else {
            continue;
        };
        let id = format!("{}:{name}", file.namespace());
        let Some(bytes) = host.resource(PackType::ClientResources, &file) else {
            continue;
        };
        let read = lenient::read(&bytes)
            .map_err(|wrong| wrong.to_string())
            .and_then(|json| one(host, &id, &json));
        match read {
            Ok(Some(guide)) => {
                found.insert(id.into(), guide);
            }
            Ok(None) => {}
            Err(why) => {
                say!("[guideme] Couldn't parse data file '{id}' from '{file}': {why}");
            }
        }
    }
    found
}

/// `DataDrivenGuide.CODEC`. None when its conditions aren't met.
fn one(host: &dyn ClientHost, id: &str, json: &Value) -> Result<Option<Guide>, String> {
    let mut json = json.as_object().ok_or_else(|| not_a_map(json))?;
    if let Some(conditions) = json.get("neoforge:conditions") {
        let conditions = conditions.as_array().ok_or("Not a list")?;
        let mut met = true;
        for condition in conditions {
            // Each must be readable, also after one that isn't met.
            met &= holds(host, condition)?;
        }
        if !met {
            return Ok(None);
        }
        if let Some(value) = json.get("neoforge:value") {
            json = value.as_object().ok_or_else(|| not_a_map(value))?;
        }
    }
    let mut guide = Guide::new(id);
    if let Some(item) = json.get("item_settings") {
        guide.item = item_settings(host, item.as_object().ok_or_else(|| not_a_map(item))?)?;
    }
    if let Some(language) = json.get("default_language") {
        guide.default_language = text(language)?.to_owned();
    }
    if let Some(colors) = json.get("custom_colors") {
        for (name, color) in colors.as_object().ok_or_else(|| not_a_map(colors))? {
            let name = Identifier::parse(name).map_err(|_| not_a_name(name))?;
            let one = |mode: &str| {
                let color = color.get(mode).ok_or_else(|| format!("No key {mode}"))?;
                Ok::<_, String>(hex_to_rgb(text(color)?))
            };
            // The light one is always the one that shows. The original reads the two the wrong way round (B108).
            one("dark_mode")?;
            let shown = one("light_mode")?;
            guide.colors.insert(name.to_string(), Color::Fixed(shown));
        }
    }
    Ok(Some(guide))
}

fn not_a_map(value: &Value) -> String {
    format!("Not a JSON object: {value}")
}

fn not_a_name(name: &str) -> String {
    format!("Not a valid resource location: {name}")
}

fn text(value: &Value) -> Result<&str, String> {
    value
        .as_str()
        .ok_or_else(|| format!("Not a string: {value}"))
}

/// `GuideItemSettings.CODEC`.
fn item_settings(host: &dyn ClientHost, json: &Map<String, Value>) -> Result<ItemSettings, String> {
    let read = |json: &Value| -> Result<Text, String> {
        host.text_from_json(&json.to_string())
            .ok()
            .flatten()
            .ok_or_else(|| format!("Not a text: {json}"))
    };
    let name = json.get("display_name").map(read).transpose()?;
    let tooltip = match json.get("tooltip_lines") {
        Some(lines) => {
            let lines = lines.as_array().ok_or("Not a list")?;
            lines.iter().map(read).collect::<Result<_, _>>()?
        }
        None => Vec::new(),
    };
    let model = match json.get("model") {
        Some(model) => {
            let model = text(model)?;
            let id = Identifier::parse(model).map_err(|_| not_a_name(model))?;
            Some(id.to_string())
        }
        None => None,
    };
    Ok(ItemSettings {
        name,
        tooltip,
        model,
    })
}

/// NeoForge's conditions at the top of a file. Where the original reads guides no lists and tags of the game are known, so
/// nothing is registered there and every tag is empty.
fn holds(host: &dyn ClientHost, condition: &Value) -> Result<bool, String> {
    let get = |name: &str| condition.get(name).ok_or_else(|| format!("No key {name}"));
    let all = |name: &str| -> Result<Vec<bool>, String> {
        let list = get(name)?.as_array().ok_or("Not a list")?;
        list.iter().map(|inner| holds(host, inner)).collect()
    };
    let kind = text(get("type")?)?;
    let named = Identifier::parse(kind).map_err(|_| not_a_name(kind))?;
    let id = |name: &str| {
        let id = text(get(name)?)?;
        Identifier::parse(id).map_err(|_| not_a_name(id))
    };
    match named.to_string().as_str() {
        "neoforge:always" => Ok(true),
        "neoforge:never" => Ok(false),
        "neoforge:and" => Ok(all("values")?.iter().all(|met| *met)),
        "neoforge:or" => Ok(all("values")?.iter().any(|met| *met)),
        "neoforge:not" => Ok(!holds(host, get("value")?)?),
        "neoforge:mod_loaded" => {
            let wanted = text(get("modid")?)?;
            Ok(matches!(wanted, "minecraft" | "neoforge")
                || host.loaded_mod_ids().iter().any(|own| own == wanted))
        }
        "neoforge:registered" => id("value").map(|_| false),
        "neoforge:tag_empty" => id("tag").map(|_| true),
        "neoforge:feature_flags_enabled" => {
            let flags = get("flags")?.as_array().ok_or("Not a list")?;
            if flags.is_empty() {
                return Err(
                    "FeatureFlagsEnabledCondition requires a non-empty feature flag set".into(),
                );
            }
            let mut met = true;
            for flag in flags {
                let flag = text(flag)?;
                let flag = Identifier::parse(flag).map_err(|_| not_a_name(flag))?;
                met &= flag.to_string() == "minecraft:vanilla";
            }
            Ok(met)
        }
        _ => Err(format!(
            "Unknown registry key in ResourceKey[minecraft:root / neoforge:condition_codecs]: {named}"
        )),
    }
}
