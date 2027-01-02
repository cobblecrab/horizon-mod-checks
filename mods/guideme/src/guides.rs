//! A guide: its pages, what stands in the list at the left, and which page is about which item. `MutableGuide`,
//! `NavigationTree`, `ItemIndex`, `CategoryIndex` and `LangUtil`.
use crate::color::Color;
use crate::layout::tree::Anchor;
use crate::md::{self, Kind, Node};
use crate::page::front::Front;
use crate::page::ids;
use crate::page::yaml::Yaml;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// `ParsedGuidePage`.
#[derive(Clone, Debug)]
pub struct Page {
    /// The resource pack it comes from.
    pub pack: String,
    pub id: Arc<str>,
    pub text: String,
    pub tree: Node,
    pub front: Front,
    pub language: String,
}

impl Page {
    /// `PageCompiler.parse`. The second part says what is wrong with it.
    pub fn read(pack: &str, language: &str, id: &str, text: &str) -> (Page, Vec<String>) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut wrong = Vec::new();
        let tree = md::parse(&text).unwrap_or_else(|fail| {
            let (at, why) = match fail {
                md::Fail::Page { message, at } => (
                    at.map(|at| format!(" at line {} column {}", at.line, at.column)),
                    format!("guideme.libs.micromark.ParseException: {message}"),
                ),
                md::Fail::Crash(why) => (None, why),
            };
            let at = at.unwrap_or_default();
            let message = format!(
                "Failed to parse GuideME page {id} (lang: {language}){at} from resource pack {pack}"
            );
            wrong.push(message.clone());
            Node::with(
                Kind::Root,
                vec![
                    Node::with(Kind::Heading(1), vec![Node::text("PARSING ERROR")]),
                    Node::with(
                        Kind::Paragraph,
                        vec![Node::text(format!("{message}: \n{why}"))],
                    ),
                ],
            )
        });
        let mut front = None;
        for child in &tree.children {
            let Kind::Yaml(text) = &child.kind else {
                continue;
            };
            if front.is_some() {
                wrong.push("Found more than one frontmatter!".to_owned());
                continue;
            }
            match Front::read(id, text) {
                Ok(read) => front = Some(read),
                Err(why) => {
                    wrong.push(format!("Failed to parse frontmatter for page {id}: {why}"));
                    break;
                }
            }
        }
        let page = Page {
            pack: pack.to_owned(),
            id: id.into(),
            text,
            tree,
            front: front.unwrap_or_default(),
            language: language.to_owned(),
        };
        (page, wrong)
    }

    /// `toString`.
    pub fn told(&self) -> String {
        if ids::namespace(&self.id) == self.pack {
            self.id.to_string()
        } else {
            format!("{} (from {})", self.id, self.pack)
        }
    }
}

/// `NavigationNode`: a page in the list at the left.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub page: Arc<str>,
    pub title: String,
    pub children: Vec<Entry>,
    pub position: i32,
    pub max_depth: Option<i32>,
    /// The item that stands before it, with what it says about its components.
    pub icon: Option<Icon>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    pub item: String,
    pub components: Option<Yaml>,
}

/// `NavigationTree`.
#[derive(Clone, Debug, Default)]
pub struct Navigation {
    pub roots: Vec<Entry>,
    known: HashMap<Arc<str>, Entry>,
}

impl Navigation {
    pub fn find(&self, page: &str) -> Option<&Entry> {
        self.known.get(page)
    }

    /// `NavigationTree.build`.
    pub fn build<'a>(
        pages: impl Iterator<Item = &'a Page>,
        is_item: &dyn Fn(&str) -> bool,
        wrong: &mut Vec<String>,
    ) -> Navigation {
        // In the order they are first named.
        let mut all: Vec<Arc<str>> = Vec::new();
        let mut found: HashMap<Arc<str>, (Option<&Page>, Vec<&Page>)> = HashMap::new();
        for page in pages {
            let Some(navigation) = &page.front.navigation else {
                continue;
            };
            if !found.contains_key(&page.id) {
                all.push(page.id.clone());
            }
            found.entry(page.id.clone()).or_default().0 = Some(page);
            if let Some(parent) = &navigation.parent {
                if !found.contains_key(parent) {
                    all.push(parent.clone());
                }
                found.entry(parent.clone()).or_default().1.push(page);
            }
        }
        let mut maker = Maker {
            found,
            is_item,
            known: HashMap::new(),
            roots: Vec::new(),
            wrong,
        };
        for id in &all {
            maker.entry(id, &mut HashSet::new());
        }
        let mut roots = maker.roots;
        sort(&mut roots);
        Navigation {
            roots,
            known: maker.known,
        }
    }
}

fn sort(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        a.position
            .cmp(&b.position)
            .then_with(|| by_units(&a.title, &b.title))
    });
}

/// Java compares texts by their 16-bit parts.
pub fn by_units(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

struct Maker<'a, 'b> {
    found: HashMap<Arc<str>, (Option<&'a Page>, Vec<&'a Page>)>,
    is_item: &'b dyn Fn(&str) -> bool,
    known: HashMap<Arc<str>, Entry>,
    roots: Vec<Entry>,
    wrong: &'b mut Vec<String>,
}

impl Maker<'_, '_> {
    /// `createNode`. `parents` keeps all pages that were seen on the way, also those beside each other, as the original
    /// does.
    fn entry(&mut self, id: &Arc<str>, parents: &mut HashSet<Arc<str>>) -> Option<Entry> {
        if !parents.insert(id.clone()) {
            self.wrong.push(format!(
                "Detected a cycle in the navigation tree parent-child relationship for page {id}"
            ));
            return None;
        }
        let (page, children) = self.found.get(id)?.clone();
        let Some(page) = page else {
            let children: Vec<String> = children.iter().map(|child| child.told()).collect();
            self.wrong.push(format!(
                "Pages [{}] had unknown navigation parent {id}",
                children.join(", ")
            ));
            return None;
        };
        let navigation = page.front.navigation.as_ref()?;
        let icon = navigation.icon.as_ref().and_then(|item| {
            if !(self.is_item)(item) {
                self.wrong.push(format!(
                    "Couldn't find icon {item} for icon of page {}",
                    page.told()
                ));
                return None;
            }
            Some(Icon {
                item: item.clone(),
                components: navigation.icon_components.clone(),
            })
        });
        let mut inside: Vec<Entry> = children
            .iter()
            .filter_map(|child| self.entry(&child.id, parents))
            .collect();
        sort(&mut inside);
        let entry = Entry {
            page: page.id.clone(),
            title: navigation.title.clone(),
            children: inside,
            position: navigation.position,
            max_depth: navigation.max_depth,
            icon,
        };
        self.known.insert(page.id.clone(), entry.clone());
        if navigation.parent.is_none() {
            self.roots.push(entry.clone());
        }
        Some(entry)
    }
}

/// `GuideItemSettings`, as they stand in the guide's file: texts and the name of a model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemSettings {
    pub name: Option<mod_api::Text>,
    pub tooltip: Vec<mod_api::Text>,
    pub model: Option<String>,
}

/// `MutableGuide`.
#[derive(Clone, Debug)]
pub struct Guide {
    pub id: Arc<str>,
    /// Where its files are, `guides/<namespace>/<name>`.
    pub folder: String,
    pub default_language: String,
    pub start: Arc<str>,
    /// Whether holding the key on an item may open it.
    pub hotkey: bool,
    pub item: ItemSettings,
    pub colors: HashMap<String, Color>,
    pub pages: BTreeMap<Arc<str>, Arc<Page>>,
    pub navigation: Navigation,
    items: HashMap<String, Anchor>,
    categories: HashMap<String, Vec<Anchor>>,
}

impl Guide {
    pub fn new(id: &str) -> Guide {
        let (namespace, path) = (ids::namespace(id), ids::path(id));
        Guide {
            id: id.into(),
            folder: format!("guides/{namespace}/{path}"),
            default_language: "en_us".to_owned(),
            start: format!("{namespace}:index.md").into(),
            hotkey: true,
            item: ItemSettings::default(),
            colors: HashMap::new(),
            pages: BTreeMap::new(),
            navigation: Navigation::default(),
            items: HashMap::new(),
            categories: HashMap::new(),
        }
    }

    pub fn page(&self, id: &str) -> Option<&Arc<Page>> {
        self.pages.get(id)
    }

    /// `ItemIndex.get`: the page about an item.
    pub fn about(&self, item: &str) -> Option<&Anchor> {
        self.items.get(item)
    }

    /// `CategoryIndex.get`.
    pub fn category(&self, name: &str) -> &[Anchor] {
        self.categories.get(name).map_or(&[], Vec::as_slice)
    }

    /// `setPages`. What is wrong with them comes back.
    pub fn set_pages(
        &mut self,
        pages: BTreeMap<Arc<str>, Arc<Page>>,
        is_item: &dyn Fn(&str) -> bool,
    ) -> Vec<String> {
        self.pages = pages;
        let mut wrong = Vec::new();
        self.items.clear();
        self.categories.clear();
        for page in self.pages.values() {
            let id = &page.id;
            for item in listed(page, "item_ids", &mut wrong) {
                let item = match ids::resolve(&item, ids::namespace(id)) {
                    Ok(item) => item,
                    Err(_) => {
                        wrong.push(format!(
                            "Page {id} contains a malformed item_ids frontmatter entry: {item}"
                        ));
                        continue;
                    }
                };
                if !is_item(&item) {
                    wrong.push(format!(
                        "Page {id} references an unknown item {item} in its item_ids frontmatter"
                    ));
                } else if let Some(before) =
                    self.items.insert(item.clone(), Anchor::page(id.clone()))
                {
                    wrong.push(format!(
                        "Key conflict in index Item Index: {item} is used by pages {} and {}",
                        page.told(),
                        before.page
                    ));
                }
            }
            for category in listed(page, "categories", &mut wrong) {
                self.categories
                    .entry(category)
                    .or_default()
                    .push(Anchor::page(id.clone()));
            }
        }
        self.navigation =
            Navigation::build(self.pages.values().map(|page| &**page), is_item, &mut wrong);
        wrong
    }
}

/// The texts of a list in a page's settings.
fn listed(page: &Page, name: &str, wrong: &mut Vec<String>) -> Vec<String> {
    let id = &page.id;
    let Some(value) = page.front.other(name) else {
        return Vec::new();
    };
    let list = match value {
        Yaml::List(list) => list.to_vec(),
        // `!!pairs` is a list of lists in Java.
        Yaml::Pairs(pairs) => vec![Yaml::Null; pairs.len()],
        _ => {
            wrong.push(format!("Page {id} contains malformed {name} frontmatter"));
            return Vec::new();
        }
    };
    let mut texts = Vec::new();
    for one in list {
        match one.text() {
            Some(text) => texts.push(text.to_owned()),
            None => wrong.push(format!(
                "Page {id} contains a malformed {name} frontmatter entry: {one:?}"
            )),
        }
    }
    texts
}

/// `LangUtil.getLangFromPageId`: the language of a translated page, `ns:_de_de/page.md`.
pub fn language_of<'a>(page: &'a str, languages: &HashSet<String>) -> Option<&'a str> {
    let (folder, file) = ids::path(page).split_once('/')?;
    let language = folder.strip_prefix('_')?;
    (!file.is_empty() && languages.contains(language)).then_some(language)
}

/// `LangUtil.stripLangFromPageId`.
pub fn without_language(page: &str, languages: &HashSet<String>) -> String {
    match language_of(page, languages) {
        Some(language) => format!(
            "{}:{}",
            ids::namespace(page),
            &ids::path(page)[language.len() + 2..]
        ),
        None => page.to_owned(),
    }
}

/// `LangUtil.getTranslatedAsset`.
pub fn translated(page: &str, language: &str) -> String {
    format!("{}:_{language}/{}", ids::namespace(page), ids::path(page))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `LangUtilTest`.
    #[test]
    fn languages_as_in_the_original() {
        let languages: HashSet<String> = ["de_de", "fr_fr", "en_us", "es_es"]
            .map(String::from)
            .into();
        for (page, language, plain) in [
            ("ns:_de_de/a/b/d/e.md", Some("de_de"), "ns:a/b/d/e.md"),
            ("ns:de_de/a/b/d/e.md", None, "ns:de_de/a/b/d/e.md"),
            ("ns:_fr_fr/a/b/d/e.md", Some("fr_fr"), "ns:a/b/d/e.md"),
            ("ns:_en_us/a/b/d/e.md", Some("en_us"), "ns:a/b/d/e.md"),
            ("ns:_es_es/a/b/d/e.md", Some("es_es"), "ns:a/b/d/e.md"),
            (
                "ns:_invalid_language/a/b/d/e.md",
                None,
                "ns:_invalid_language/a/b/d/e.md",
            ),
            (
                "ns:no_lang_code/a/b/d/e.md",
                None,
                "ns:no_lang_code/a/b/d/e.md",
            ),
            ("ns:file.md", None, "ns:file.md"),
            ("ns:folder/file.md", None, "ns:folder/file.md"),
            ("ns:folder/_de_de.md", None, "ns:folder/_de_de.md"),
            ("ns:folder/_de_de/e.md", None, "ns:folder/_de_de/e.md"),
            ("ns:_de_de.md", None, "ns:_de_de.md"),
            ("ns:_de_de/", None, "ns:_de_de/"),
            ("ns:_de_de", None, "ns:_de_de"),
            ("ns:_de_de/e.md", Some("de_de"), "ns:e.md"),
        ] {
            assert_eq!(language_of(page, &languages), language, "{page}");
            assert_eq!(without_language(page, &languages), plain, "{page}");
        }
    }

    pub fn guide(pages: &[(&str, &str)]) -> (Guide, Vec<String>) {
        let mut guide = Guide::new("test:guide");
        let pages = pages.iter().map(|(id, text)| {
            let (page, wrong) = Page::read("test", "en_us", id, text);
            assert!(wrong.is_empty(), "{wrong:?}");
            (Arc::from(*id), Arc::new(page))
        });
        let pages = pages.collect();
        let wrong = guide.set_pages(pages, &|item| !item.contains("missing"));
        (guide, wrong)
    }

    #[test]
    fn the_list_at_the_left_is_sorted() {
        let page = |title: &str, more: &str| {
            format!("---\nnavigation:\n  title: {title}\n  {more}\n---\n")
        };
        let texts = [
            page("Zoo", ""),
            page("Bear", "parent: index.md"),
            page("Ant", "parent: index.md"),
            page("Last", "{parent: index.md}")
                .replace("  {parent: index.md}", "  parent: index.md\n  position: 5"),
            page("Alone", "position: -1"),
            page("Lost", "parent: nowhere.md"),
        ];
        let names = [
            "test:index.md",
            "test:b.md",
            "test:c.md",
            "test:d.md",
            "test:e.md",
            "test:f.md",
        ];
        let all: Vec<(&str, &str)> = names
            .iter()
            .zip(&texts)
            .map(|(name, text)| (*name, text.as_str()))
            .collect();
        let (guide, wrong) = guide(&all);
        let titles = |entries: &[Entry]| {
            entries
                .iter()
                .map(|entry| entry.title.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(&guide.navigation.roots), ["Alone", "Zoo"]);
        assert_eq!(
            titles(&guide.navigation.find("test:index.md").unwrap().children),
            ["Ant", "Bear", "Last"]
        );
        assert!(guide.navigation.find("test:f.md").is_some());
        assert_eq!(
            wrong,
            ["Pages [test:f.md] had unknown navigation parent test:nowhere.md"]
        );
    }

    #[test]
    fn pages_that_are_each_others_parent_end() {
        let page =
            |parent: &str| format!("---\nnavigation:\n  title: T\n  parent: {parent}\n---\n");
        let (guide, wrong) = guide(&[
            ("test:a.md", &page("b.md")),
            ("test:b.md", &page("a.md")),
            ("test:c.md", &page("c.md")),
        ]);
        assert!(guide.navigation.roots.is_empty());
        assert_eq!(wrong.len(), 3);
    }

    #[test]
    fn items_and_categories_are_found() {
        let (guide, wrong) = guide(&[
            (
                "test:a.md",
                "---\nitem_ids: [stone, 'minecraft:stick', missing, 3]\ncategories: [x, y]\n---\n",
            ),
            ("test:b.md", "---\ncategories: [x]\n---\n"),
        ]);
        assert_eq!(
            guide.about("test:stone").unwrap().page.as_ref(),
            "test:a.md"
        );
        assert!(guide.about("minecraft:stone").is_none());
        assert_eq!(guide.category("x").len(), 2);
        assert_eq!(guide.category("nothing").len(), 0);
        assert_eq!(wrong.len(), 2);
    }

    #[test]
    fn a_page_that_cant_be_read_says_so() {
        let (page, wrong) = Page::read("pack", "en_us", "test:a.md", "text\n\n<Tag");
        assert_eq!(wrong.len(), 1);
        let mut text = String::new();
        page.tree.to_text(&mut text);
        assert!(
            text.starts_with(
                "PARSING ERRORFailed to parse GuideME page test:a.md (lang: en_us) at line 3"
            ),
            "{text}"
        );
    }
}
