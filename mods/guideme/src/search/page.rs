//! What of a page can be searched: `PageIndexer`, and `GuideSearch.getPageTitle`.
use crate::guides::Page;
use crate::md::{Kind, Node, Tag};
use crate::page::attributes::{plain, plain_or};

/// Tags that show what is between them, so that gets searched. The original's own tags, `DefaultExtensions`.
const KNOWN: [&str; 18] = [
    "div",
    "a",
    "br",
    "Color",
    "CommandLink",
    "ItemLink",
    "KeyBind",
    "PlayerName",
    "Row",
    "Column",
    "ItemImage",
    "OptionalSection",
    "Recipe",
    "RecipeFor",
    "RecipesFor",
    "BlockImage",
    "CategoryIndex",
    "SubPages",
];

struct Reader {
    text: String,
    /// What stands between two things.
    between: char,
    wrong: Vec<String>,
}

impl Reader {
    fn all(&mut self, nodes: &[Node]) {
        for node in nodes {
            self.one(node);
        }
    }

    fn said(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn one(&mut self, node: &Node) {
        match &node.kind {
            Kind::ThematicBreak | Kind::Break => self.text.push(self.between),
            Kind::List { .. } => {
                for item in &node.children {
                    if let Kind::ListItem { .. } = item.kind {
                        self.all(&item.children);
                    }
                }
            }
            Kind::Code { value, .. } | Kind::Text(value) | Kind::InlineCode(value) => {
                self.said(value);
            }
            Kind::Heading(_)
            | Kind::Blockquote
            | Kind::Paragraph
            | Kind::Strong
            | Kind::Emphasis
            | Kind::Delete => self.all(&node.children),
            Kind::Yaml(_) => {}
            Kind::Table(_) => {
                for cell in node.children.iter().flat_map(|row| &row.children) {
                    self.all(&cell.children);
                }
            }
            Kind::Link { title, .. } => {
                self.said(title.as_deref().unwrap_or_default());
                self.all(&node.children);
            }
            Kind::Image { title, alt, .. } => {
                self.said(title.as_deref().unwrap_or_default());
                self.said(alt);
            }
            Kind::Block(tag) | Kind::Inline(tag) => self.tag(tag, node),
            other => self.wrong.push(format!(
                "Unhandled node type in guide search indexing: {other:?}"
            )),
        }
        self.text.push(self.between);
    }

    fn tag(&mut self, tag: &Tag, node: &Node) {
        let name = tag.name.as_deref().unwrap_or("null");
        // What can't be read as a text is a crash in the original, and an error on the page in ours.
        let title = match name {
            "a" | "CommandLink" => plain_or(node, "title", "")
                .ok()
                .filter(|title| !title.trim().is_empty()),
            "FloatingImage" => plain(node, "title").ok().flatten(),
            _ => None,
        };
        self.said(title.unwrap_or_default());
        match name {
            "FloatingImage" | "ItemGrid" | "GameScene" => {}
            _ if KNOWN.contains(&name) || crate::api::item_text(name).is_some() => self.all(&node.children),
            _ => self.wrong.push(format!(
                "Unhandled custom MDX element in guide search indexing: {name}"
            )),
        }
    }
}

/// The title and the text of a page, and what the log says about it.
pub fn read(page: &Page) -> (String, String, Vec<String>) {
    let mut reader = Reader {
        text: String::new(),
        between: '\n',
        wrong: Vec::new(),
    };
    reader.all(&page.tree.children);
    let text = std::mem::take(&mut reader.text);
    let first = |node: &&Node| matches!(node.kind, Kind::Heading(1));
    let title = if let Some(navigation) = &page.front.navigation {
        navigation.title.clone()
    } else if let Some(heading) = page.tree.children.iter().find(first) {
        reader.between = ' ';
        reader.all(&heading.children);
        reader.text
    } else {
        page.id.to_string()
    };
    (title, text, reader.wrong)
}
