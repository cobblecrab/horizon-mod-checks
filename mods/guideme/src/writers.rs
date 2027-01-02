//! Help for people who write a guide, off unless a file asks for it: pages from a folder on the computer that change in the
//! open game (`GuideSourceWatcher`), a guide that opens as soon as the game has started, and a check of its pages
//! (`GuideOnStartup`). In Java these are options of the command that starts the game. Horizon has no place for those, so here
//! the same names stand in `config/guideme-writers.txt`, one on each line.
use crate::guides::{Page, language_of, translated, without_language};
use crate::layout::tree::Anchor;
use crate::page::ids;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LockResult, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// Beside the original's own settings.
pub const FILE: &str = "guideme-writers.txt";

/// How long the folder is left alone between two looks.
const PAUSE: Duration = Duration::from_millis(250);

pub type Pages = BTreeMap<Arc<str>, Arc<Page>>;

/// What the file says.
#[derive(Clone, Debug, Default)]
pub struct Options(HashMap<String, String>);

impl Options {
    /// `name=value`, as after Java's `-D`, which may stand there too.
    pub fn read(text: &str) -> Options {
        let lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
        let lines = lines.filter(|line| !line.starts_with('#'));
        let pairs =
            lines.filter_map(|line| line.strip_prefix("-D").unwrap_or(line).split_once('='));
        Options(
            pairs
                .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
                .collect(),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    /// The folder with pages of a guide, and the namespace they are in.
    pub fn sources(&self, guide: &str) -> Option<(PathBuf, String)> {
        let (own, path) = (ids::namespace(guide), ids::path(guide));
        let folder = self.get(&format!("guideme.{own}.{path}.sources"))?;
        let namespace = self.get(&format!("guideme.{own}.{path}.sourcesNamespace"));
        Some((folder.into(), namespace.unwrap_or(own).to_owned()))
    }

    /// The guide to open when the game has started, with a page and a place on it.
    pub fn shown(&self) -> Option<Result<(String, Option<Anchor>), ids::Fail>> {
        let text = self.get("guideme.showOnStartup")?;
        let read = || {
            let (guide, page) = text
                .split_once('!')
                .map_or((text, None), |(guide, page)| (guide, Some(page)));
            let anchor = page.map(|page| {
                let (page, place) = page
                    .split_once('#')
                    .map_or((page, None), |(page, place)| (page, Some(place)));
                Ok(Anchor {
                    place: place.map(str::to_owned),
                    ..Anchor::page(ids::read(page)?)
                })
            });
            Ok((ids::read(guide)?, anchor.transpose()?))
        };
        Some(read())
    }

    /// The guides whose pages are looked over when the game has started, each once.
    pub fn checked(&self) -> Vec<Result<String, ids::Fail>> {
        let mut all: Vec<Result<String, ids::Fail>> = Vec::new();
        for guide in self
            .get("guideme.validateAtStartup")
            .into_iter()
            .flat_map(|text| text.split(','))
        {
            let guide = ids::read(guide);
            if !all.contains(&guide) {
                all.push(guide);
            }
        }
        all
    }
}

/// What is behind a lock, also when somebody fell over while they had it.
fn lock<T>(got: LockResult<MutexGuard<'_, T>>) -> MutexGuard<'_, T> {
    got.unwrap_or_else(PoisonError::into_inner)
}

/// A page file, and whether it's gone.
type Event = (PathBuf, bool);

/// `GuideSourceWatcher`.
#[derive(Debug)]
pub struct Sources {
    pub folder: PathBuf,
    pub namespace: String,
    pack: String,
    events: Mutex<Vec<Event>>,
}

/// The languages a page can be in.
#[derive(Clone, Copy)]
pub struct Languages<'a> {
    pub all: &'a HashSet<String>,
    pub now: &'a str,
    pub default: &'a str,
}

/// Every file in a folder and the folders in it, sorted.
pub fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = walk(folder);
    found.sort();
    found
}

/// `Files.walk`: the same in the order in which the disk names them.
pub fn walk(folder: &Path) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => {
            say!(
                "[guideme] Failed to list all pages in {}: {error}",
                folder.display()
            );
            return Vec::new();
        }
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        // A folder that is only linked isn't walked into, as in Java.
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            found.extend(walk(&entry.path()));
        } else {
            found.push(entry.path());
        }
    }
    found
}

impl Sources {
    /// Watches the folder until nobody has this anymore.
    pub fn watch(folder: PathBuf, namespace: String, is_mod: bool) -> Result<Arc<Sources>, String> {
        if !folder.is_dir() {
            return Err(format!(
                "Cannot find the specified folder with guidebook sources: {}",
                folder.display()
            ));
        }
        say!(
            "[guideme] Watching guidebook sources in {}",
            folder.display()
        );
        let pack = if is_mod {
            format!("mod:{namespace}")
        } else {
            namespace.clone()
        };
        let sources = Arc::new(Sources {
            folder,
            namespace,
            pack,
            events: Mutex::default(),
        });
        let mut before = sources.seen();
        let weak = Arc::downgrade(&sources);
        let watching = std::thread::Builder::new()
            .name("GuideMELiveReloadWatcher".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(PAUSE);
                    let Some(sources) = weak.upgrade() else {
                        return;
                    };
                    let now = sources.seen();
                    let changed = now
                        .iter()
                        .filter(|(file, at)| before.get(*file) != Some(at));
                    let gone = before.keys().filter(|file| !now.contains_key(*file));
                    let changed = changed.map(|(file, _)| (file.clone(), false));
                    lock(sources.events.lock())
                        .extend(gone.map(|file| (file.clone(), true)).chain(changed));
                    before = now;
                }
            });
        if let Err(error) = watching {
            let folder = sources.folder.display();
            say!(
                "[guideme] Failed to watch for changes in the guidebook sources at {folder}: {error}"
            );
        }
        Ok(sources)
    }

    /// The pages that are there, when each was saved and how long it is.
    fn seen(&self) -> BTreeMap<PathBuf, (Option<SystemTime>, u64)> {
        let pages = files(&self.folder)
            .into_iter()
            .filter(|file| self.page(file).is_some());
        let seen = pages.filter_map(|file| {
            let about = std::fs::metadata(&file).ok()?;
            Some((file, (about.modified().ok(), about.len())))
        });
        seen.collect()
    }

    /// `getPageId`. None for a file that is no page.
    fn page(&self, file: &Path) -> Option<String> {
        let path = file
            .strip_prefix(&self.folder)
            .ok()?
            .to_str()?
            .replace('\\', "/");
        path.ends_with(".md")
            .then(|| ids::named(&self.namespace, &path).ok())
            .flatten()
    }

    /// A picture or a structure beside the pages. The error is one that isn't just a missing file.
    pub fn file(&self, id: &str) -> Result<Option<Vec<u8>>, String> {
        if ids::namespace(id) != self.namespace {
            return Ok(None);
        }
        let file = self.folder.join(ids::path(id));
        match std::fs::read(&file) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(format!("Failed to open guidebook asset {}", file.display())),
        }
    }

    fn read(&self, file: &Path, language: &str, id: &str) -> Option<Arc<Page>> {
        match std::fs::read(file) {
            Ok(bytes) => {
                let (page, wrong) =
                    Page::read(&self.pack, language, id, &String::from_utf8_lossy(&bytes));
                wrong
                    .iter()
                    .for_each(|wrong| say!("[guideme] {wrong}"));
                Some(Arc::new(page))
            }
            Err(error) => {
                say!(
                    "[guideme] Failed to reload guidebook page {}: {error}",
                    file.display()
                );
                None
            }
        }
    }

    /// `loadAll`: every page once, in the player's language when it is there. What changed until now is in it.
    pub fn all(&self, languages: Languages<'_>) -> Pages {
        let start = Instant::now();
        lock(self.events.lock()).clear();
        let there: BTreeMap<String, PathBuf> = files(&self.folder)
            .into_iter()
            .filter_map(|file| Some((self.page(&file)?, file)))
            .collect();
        say!("[guideme] Loading {} guidebook pages", there.len());
        let mut pages = Pages::new();
        for (id, file) in &there {
            if language_of(id, languages.all).is_some() {
                continue;
            }
            let own = there
                .get(&translated(id, languages.now))
                .map(|file| (file, languages.now));
            let (file, language) = own.unwrap_or((file, languages.default));
            if let Some(page) = self.read(file, language, id) {
                pages.insert(page.id.clone(), page);
            }
        }
        say!(
            "[guideme] Loaded {} pages from {} in {:?}",
            pages.len(),
            self.folder.display(),
            start.elapsed()
        );
        pages
    }

    pub fn is_changed(&self) -> bool {
        !lock(self.events.lock()).is_empty()
    }

    /// `takeChanges` and `applyChanges`: puts what changed in `pages`, and gives the names of the pages that did.
    pub fn changed(&self, pages: &mut Pages, languages: Languages<'_>) -> HashSet<String> {
        let events = std::mem::take(&mut *lock(self.events.lock()));
        // Each with its language, when the file says one.
        let mut changes: Vec<(Option<String>, String, Option<Arc<Page>>)> = Vec::new();
        for (file, gone) in events {
            let Some(id) = self.page(&file) else { continue };
            let language = language_of(&id, languages.all).map(str::to_owned);
            let id = without_language(&id, languages.all);
            changes.retain(|(there, page, _)| *there != language || *page != id);
            let plain = self.folder.join(ids::path(&id));
            if gone && file != plain && plain.is_file() {
                // The page in the guide's own language takes the place of the one in the player's. The original means to do
                // that, but looks for it in the wrong place (B118).
                let page = self.read(&plain, languages.default, &id);
                changes.extend(page.map(|page| (language, id, Some(page))));
            } else if gone {
                // What is gone comes first.
                changes.insert(0, (language, id, None));
            } else if let Some(page) =
                self.read(&file, language.as_deref().unwrap_or(languages.default), &id)
            {
                changes.push((language, id, Some(page)));
            }
        }
        let is_default = |language: &Option<String>| {
            language
                .as_deref()
                .is_none_or(|own| own == languages.default)
        };
        changes.retain(|(language, ..)| {
            is_default(language) || language.as_deref() == Some(languages.now)
        });
        let mut changed = HashSet::new();
        for (at, (language, id, page)) in changes.iter().enumerate() {
            let later = changes[at + 1..].iter().any(|(_, other, _)| other == id);
            let translated = pages
                .get(&**id)
                .is_some_and(|page| page.language != languages.default);
            if later || (translated && is_default(language)) {
                continue;
            }
            match page {
                Some(page) => pages.insert(page.id.clone(), page.clone()),
                None => pages.remove(&**id),
            };
            changed.insert(id.clone());
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_read_as_java_reads_its_own() {
        let options = Options::read(
            "# a note\n-Dguideme.a.b/c.sources=C:\\pages\\x = y\n guideme.showOnStartup = a:b/c!a:p.md#here\n\
             guideme.validateAtStartup=a:b,c,a:b,A\nnothing\n",
        );
        let sources = options.sources("a:b/c");
        assert_eq!(sources, Some(("C:\\pages\\x = y".into(), "a".into())));
        assert_eq!(options.sources("a:b"), None);
        let anchor = Anchor {
            page: "a:p.md".into(),
            place: Some("here".into()),
        };
        assert_eq!(options.shown(), Some(Ok(("a:b/c".into(), Some(anchor)))));
        let checked = options.checked();
        assert_eq!(checked[..2], [Ok("a:b".into()), Ok("minecraft:c".into())]);
        assert!(checked.len() == 3 && checked[2].is_err());
        assert!(Options::read("").shown().is_none());
    }

    /// What `devlive.sh` did in the real Java game.
    #[test]
    fn pages_change_as_in_java() {
        let folder = std::env::temp_dir().join(format!("guideme-writers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        for inner in ["_de_de", "_fr_fr"] {
            std::fs::create_dir_all(folder.join(inner)).unwrap();
        }
        let save = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
        save("a.md", "# A");
        save("b.md", "# B");
        save("Not a page.md", "# no");
        save("_de_de/b.md", "# B deutsch");
        let sources = Sources {
            folder: folder.clone(),
            namespace: "x".into(),
            pack: "x".into(),
            events: Mutex::default(),
        };
        let all = ["en_us", "de_de", "fr_fr"].map(str::to_owned).into();
        let languages = Languages {
            all: &all,
            now: "de_de",
            default: "en_us",
        };
        let mut pages = sources.all(languages);
        let texts = |pages: &Pages| {
            let each = pages
                .values()
                .map(|page| format!("{} {} {}", page.id, page.language, page.text));
            each.collect::<Vec<_>>()
        };
        assert_eq!(
            texts(&pages),
            ["x:a.md en_us # A", "x:b.md de_de # B deutsch"]
        );
        let happen = |events: &[(&str, bool)], pages: &mut Pages| {
            let events = events.iter().map(|(name, gone)| (folder.join(name), *gone));
            lock(sources.events.lock()).extend(events);
            let mut changed: Vec<String> = sources.changed(pages, languages).into_iter().collect();
            changed.sort();
            changed
        };
        // Another language doesn't count, and neither does the guide's own where the player's is shown.
        save("b.md", "# B again");
        save("_fr_fr/a.md", "# A francais");
        assert!(happen(&[("b.md", false), ("_fr_fr/a.md", false)], &mut pages).is_empty());
        save("a.md", "# A again");
        assert_eq!(
            happen(&[("a.md", true), ("a.md", false)], &mut pages),
            ["x:a.md"]
        );
        assert_eq!(
            texts(&pages),
            ["x:a.md en_us # A again", "x:b.md de_de # B deutsch"]
        );
        assert_eq!(happen(&[("_de_de/b.md", true)], &mut pages), ["x:b.md"]);
        assert_eq!(texts(&pages)[1], "x:b.md en_us # B again");
        save("b.md", "# B third");
        assert_eq!(happen(&[("b.md", false)], &mut pages), ["x:b.md"]);
        assert_eq!(texts(&pages)[1], "x:b.md en_us # B third");
        std::fs::remove_file(folder.join("b.md")).unwrap();
        assert_eq!(
            happen(&[("b.md", true), ("_de_de/b.md", true)], &mut pages),
            ["x:b.md"]
        );
        assert_eq!(texts(&pages), ["x:a.md en_us # A again"]);
        assert_eq!(sources.file("x:a.md"), Ok(Some(b"# A again".to_vec())));
        assert_eq!(
            (sources.file("y:a.md"), sources.file("x:c.md")),
            (Ok(None), Ok(None))
        );
        assert!(sources.file("x:_de_de").is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
