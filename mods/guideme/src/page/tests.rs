//! Pages put together with a small made-up game.
use super::compile::{Done, compile};
use super::game::{Files, Found, Game, NoProperty, Refused};
use super::recipes::{Display, Kind as Making, Recipe};
use crate::guides::{Guide, Icon, Page};
use crate::layout::rect::Size;
use crate::layout::tree::{Document, Float, Kind, Link, PieceKind, Shape, Tooltip};
use crate::scene::view::MarkShape;
use crate::scene::world::{Being, Cell, World};
use mod_api::{
    BlockKey, BlockState, BlockStateRecord, Compound, GuiEntity, Hooks, ItemKey, ItemStack,
    Registrar, RegistrationContext, SceneEntity, Text,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Default)]
struct Pretend {
    files: HashMap<String, Vec<u8>>,
    recipes: Vec<Arc<Recipe>>,
    quiet: bool,
}

const BLOCKS: [&str; 2] = ["minecraft:stone", "minecraft:fence"];
const ITEMS: [&str; 3] = ["minecraft:stick", "minecraft:sword", "minecraft:coal"];

#[derive(Default)]
struct Keys {
    items: Vec<ItemKey>,
    blocks: Vec<BlockKey>,
}

/// Asks the pretend game for the items and blocks used here. That goes once, they stay good after it.
fn keys() -> &'static Keys {
    static KEYS: OnceLock<Keys> = OnceLock::new();
    #[derive(Default)]
    struct Asks(Arc<Mutex<Keys>>);
    #[mod_api::horizon_mod]
    impl Hooks for Asks {
        fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
            let mut keys = self.0.lock().unwrap();
            keys.items = ITEMS.map(|id| registrar.item_key(id)).into();
            keys.blocks = BLOCKS.map(|id| registrar.block_key(id)).into();
        }
    }
    KEYS.get_or_init(|| {
        let asks = Asks::default();
        let keys = asks.0.clone();
        let mods = [mod_api::ModEntry::new("guideme", Box::new(asks))];
        mod_api::testing::with_mods(mods.into(), || std::mem::take(&mut *keys.lock().unwrap()))
    })
}

/// Stone can be lit or not, a fence can't.
pub(crate) fn state(block: usize, lit: bool) -> BlockState {
    BlockStateRecord::new(keys().blocks[block], u16::from(lit)).into()
}

fn is_stone(state: BlockState) -> bool {
    state.block() == keys().blocks[0]
}

impl Game for Pretend {
    fn is_item(&self, id: &str) -> bool {
        id.starts_with("minecraft:") && !id.contains("missing")
    }
    fn item(&self, id: &str, components: Option<&str>) -> Found {
        Found {
            stack: ITEMS.contains(&id).then(|| stack(id)),
            wrong: components
                .filter(|text| text.contains('?'))
                .map(str::to_owned),
        }
    }
    fn icon(&self, icon: &Icon) -> Option<ItemStack> {
        Some(stack(&icon.item))
    }
    fn item_name(&self, stack: &ItemStack) -> Text {
        Text::literal(if stack.item() == keys().items[0] {
            "Stick"
        } else {
            "Thing"
        })
    }
    fn say(&self, text: &Text) -> String {
        match &text.content {
            mod_api::text::TextContent::Literal(text) => text.clone(),
            mod_api::text::TextContent::Translatable { key, arguments, .. } => {
                let inside: Vec<String> = arguments.iter().map(|text| self.say(text)).collect();
                if inside.is_empty() {
                    key.clone()
                } else {
                    format!("{} of {key}", inside.join(" and "))
                }
            }
            _ => String::new(),
        }
    }
    fn key(&self, id: &str) -> Option<Text> {
        (id == "key.jump")
            .then(|| Text::translate("way", vec![Text::literal("Space"), Text::literal("Ctrl")]))
    }
    fn player(&self) -> String {
        "Someone".to_owned()
    }
    fn has_mod(&self, id: &str) -> bool {
        matches!(id, "minecraft" | "guideme")
    }
    fn recipe(&self, id: &str) -> Option<Arc<Recipe>> {
        self.recipes.iter().find(|recipe| recipe.id == id).cloned()
    }
    fn recipes_for(&self, item: &str) -> Vec<Arc<Recipe>> {
        self.recipes
            .iter()
            .filter(|_| item == "minecraft:stick")
            .cloned()
            .collect()
    }
    fn hides_missing_recipes(&self) -> bool {
        self.quiet
    }
    fn block(&self, id: &str) -> Option<BlockState> {
        BLOCKS
            .iter()
            .position(|name| *name == id)
            .map(|block| state(block, false))
    }
    fn with(
        &self,
        block: BlockState,
        property: &str,
        value: &str,
    ) -> Result<BlockState, NoProperty> {
        if !is_stone(block) || property != "lit" {
            return Err(NoProperty::Unknown);
        }
        let lit = value
            .parse()
            .map_err(|_| NoProperty::Value("lit?".to_owned()))?;
        Ok(state(0, lit))
    }
    fn same_block(&self, a: BlockState, b: BlockState) -> bool {
        a.block() == b.block()
    }
    fn put(&self, world: &mut World, place: [i32; 3], block: Option<BlockState>) {
        match block {
            Some(state) => {
                let outline = vec![[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]];
                world.put(
                    place,
                    Cell {
                        fluid: None,
                        state,
                        entity: None,
                        hidden: false,
                        outline,
                        name: String::new(),
                    },
                );
            }
            None => world.take(place),
        }
    }
    fn structure(
        &self,
        world: &mut World,
        place: [i32; 3],
        _: &[u8],
        text: bool,
    ) -> Result<(), Refused> {
        if !text {
            return Err("Couldn't read structure: no".to_owned());
        }
        self.put(world, place, Some(state(0, false)));
        Ok(())
    }
    fn data(&self, text: &str) -> Result<Option<Compound>, String> {
        match text {
            "{}" => Ok(Some(Compound::new())),
            "1" => Ok(None),
            _ => Err("bad data".to_owned()),
        }
    }
    fn entity(&self, id: &str, data: Compound) -> Option<GuiEntity> {
        (id == "minecraft:pig").then(|| GuiEntity::with_data(id, data))
    }
    fn stand(
        &self,
        _: &mut World,
        entity: GuiEntity,
        place: [f32; 3],
        yaw: f32,
        pitch: f32,
    ) -> Option<Being> {
        let place = place.map(f64::from);
        Some(Being {
            entity: SceneEntity::new(entity, place).turned(yaw, yaw, pitch),
            min: place,
            max: place.map(|part| part + 1.0),
            around: Default::default(),
        })
    }
    fn picture_size(&self, file: &[u8]) -> Option<Size> {
        (file.len() == 2).then(|| Size {
            w: i32::from(file[0]),
            h: i32::from(file[1]),
        })
    }
}

impl Files for Pretend {
    fn file(&self, id: &str) -> Option<Vec<u8>> {
        self.files.get(id).cloned()
    }
}

fn stack(id: &str) -> ItemStack {
    let index = ITEMS.iter().position(|item| *item == id).unwrap();
    ItemStack::new(keys().items[index], 1).unwrap()
}

fn made(game: &Pretend, page: &str, text: &str) -> Done<Document> {
    let mut guide = Guide::new("test:guide");
    let (page, wrong) = Page::read("test", "en_us", page, text);
    assert_eq!(wrong, Vec::<String>::new());
    let others = [
        "---\nnavigation:\n  title: One\nitem_ids: [minecraft:sword]\ncategories: [a]\n---\n",
        "nothing",
    ];
    let pages = std::iter::zip(["guideme:one.md", "guideme:two.md"], others)
        .map(|(id, text)| Page::read("test", "en_us", id, text).0)
        .chain([page.clone()])
        .map(|page| (Arc::from(&*page.id), Arc::new(page)))
        .collect();
    guide.set_pages(pages, &|id| game.is_item(id));
    compile(&guide, game, game, &page).0
}

fn page(text: &str) -> Document {
    made(&Pretend::default(), "guideme:test_page", text).unwrap()
}

fn all_text(page: &Document) -> String {
    page.root.iter().map(|block| page.text_of(*block)).collect()
}

fn said(text: &str) -> String {
    all_text(&page(text))
}

/// `ItemLinkCompilerTest`.
#[test]
fn item_links_without_a_page() {
    let game = Pretend::default();
    let on = |id, text| all_text(&made(&game, id, text).unwrap());
    let missing = "No page found for item minecraft:stick";
    assert!(
        on(
            "minecraft:test_page",
            "<ItemLink id=\"minecraft:stick\" />\n"
        )
        .contains(missing)
    );
    assert_eq!(
        on(
            "minecraft:test_page",
            "<ItemLink id=\"minecraft:stick\" optional />\n"
        ),
        "Stick"
    );
    assert_eq!(
        on("guideme:test_page", "<ItemLink id=\"minecraft:stick\" />\n"),
        "Stick"
    );
    assert!(
        on(
            "guideme:test_page",
            "<ItemLink id=\"minecraft:stick\" optional={false} />\n"
        )
        .contains(missing)
    );
}

/// `OptionalSectionCompilerTest`.
#[test]
fn sections_for_a_mod() {
    let cases = [
        ("minecraft", true),
        ("guideme", true),
        ("not_installed", false),
        ("!minecraft", false),
        ("!not_installed", true),
    ];
    for (id, shown) in cases {
        let text = said(&format!(
            "<OptionalSection modId=\"{id}\">\n  Content\n</OptionalSection>\n"
        ));
        assert_eq!(text.trim(), if shown { "Content" } else { "" }, "{id}");
    }
    let text = said("<OptionalSection>\n  Content\n</OptionalSection>\n");
    assert!(text.contains("Missing modId attribute.") && !text.contains("Content"));
}

#[test]
fn an_error_points_at_its_place() {
    assert_eq!(
        said("first\n\nsome <Nope /> text"),
        "firstsome Unhandled MDX element in flow context mdxJsxTextElement (3:6)some <Nope /> text~~~~~^ text"
    );
    assert_eq!(
        said("<Nope />"),
        "Unhandled MDX element in block context mdxJsxFlowElement (1:1)<Nope />^"
    );
}

#[test]
fn the_blocks_of_a_page() {
    let page = page(
        "# Title\n\ntext *a* **b** `c`\n\n> quote\n\n3. x\n4. y\n\n***\n\n```\ncode\n```\n\n|a|b|\n|-|:-:|\n|1|2|\n",
    );
    let kinds: Vec<&str> = page
        .root
        .iter()
        .map(|block| match &page[*block].kind {
            Kind::Text(flow) if flow.heading.is_some() => "heading",
            Kind::Text(_) => "text",
            Kind::Box(holder) => match holder.shape {
                Shape::List {
                    ordered: true,
                    start: 3,
                } => "list",
                _ => "box",
            },
            Kind::Line => "line",
            Kind::Table(_) => "table",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        ["heading", "text", "box", "list", "line", "text", "table"]
    );
    assert_eq!(all_text(&page), "Titletext a b cquotexycodeab12");
    let quote = page.children(page.root[2])[0];
    assert_eq!((page[quote].margin.top, page[quote].margin.bottom), (0, 0));
    assert_eq!(page[page.root[0]].source.as_ref().unwrap().to, "1:8");
}

fn link(page: &Document) -> (&Link, Option<&Tooltip>) {
    page.pieces
        .iter()
        .find_map(|piece| match &piece.kind {
            PieceKind::Span {
                link: Some(link),
                tooltip,
                ..
            } => Some((link, tooltip.as_ref())),
            _ => None,
        })
        .unwrap()
}

#[test]
fn links_lead_somewhere() {
    let there = page("[a](one.md#b \"tip\")");
    let (to, Some(Tooltip::Lines(lines))) = link(&there) else {
        panic!()
    };
    assert!(
        matches!(to, Link::Page(anchor) if &*anchor.page == "guideme:one.md" && anchor.place.as_deref() == Some("b"))
    );
    assert_eq!(lines, &[Text::literal("tip")]);
    let nowhere = page("[a](three.md)");
    assert_eq!(link(&nowhere).0, &Link::Dead);
    assert!(all_text(&nowhere).starts_with("Page does not exist link (1:1)"));
    let unreadable = page("[a](<b c>)\n\n![x](<b c.png>)");
    assert_eq!(link(&unreadable).0, &Link::Dead);
    assert!(all_text(&unreadable).starts_with("Invalid link"));
    assert!(
        matches!(link(&page("[a](#b)")).0, Link::Page(anchor) if &*anchor.page == "guideme:test_page" && anchor.place.as_deref() == Some("b"))
    );
    assert!(
        matches!(link(&page("<CommandLink command=\"/say x\" close>a</CommandLink>")).0,
        Link::Command { command, close: true } if command == "say x")
    );
    assert!(
        matches!(link(&page("<ItemLink id=\"minecraft:sword\" />")).0, Link::Page(anchor) if &*anchor.page == "guideme:one.md")
    );
    assert_eq!(said("<CategoryIndex category=\"a\" />"), "One");
    assert_eq!(said("<SubPages id=\"\" />"), "One");
    assert_eq!(
        said("<KeyBind id=\"key.jump\" />"),
        "Space of way".replace("Space", "Space and Ctrl")
    );
    assert_eq!(said("hi <PlayerName />"), "hi Someone");
}

#[test]
fn pictures_float_beside_the_text() {
    let mut game = Pretend::default();
    game.files.insert("guideme:a.png".to_owned(), vec![7, 9]);
    let page = made(
        &game,
        "guideme:x",
        "<FloatingImage src=\"a.png\" align=\"right\" title=\"t\" />\n\n![b](c.png)",
    )
    .unwrap();
    let mut pictures = page.blocks.iter().filter_map(|block| match &block.kind {
        Kind::Picture(picture) => Some((picture, block.margin)),
        _ => None,
    });
    let (picture, margin) = pictures.next().unwrap();
    assert_eq!(
        (picture.size, margin.left, margin.right, margin.bottom),
        (Size { w: 7, h: 9 }, 5, 0, 5)
    );
    assert_eq!(
        pictures.next().unwrap().0.title.as_deref(),
        Some("Missing image: c.png")
    );
    assert!(page.pieces.iter().any(|piece| matches!(
        piece.kind,
        PieceKind::Block {
            float: Float::Right,
            ..
        }
    )));
    assert!(made(&game, "guideme:x", "<FloatingImage />").is_err());
}

#[test]
fn a_scene_with_marks() {
    let text = "<GameScene zoom=\"2\" interactive={true}>\n<Block id=\"stone\" />\n<Block id=\"stone\" x=\"2\" p:lit=\"true\" />\n\
        <Entity id=\"minecraft:pig\" />\n<BlockAnnotationTemplate id=\"stone\" p:lit=\"true\">\n\
        <DiamondAnnotation pos=\".5 1 .5\" color=\"#ff0000\">\n    **hi**\n</DiamondAnnotation>\n</BlockAnnotationTemplate>\n\
        <BoxAnnotation min=\"1 1 1\" max=\"0 0 0\" />\n</GameScene>";
    let text = text.replace("\"stone\"", "\"minecraft:stone\"");
    let page = page(&text);
    let scene = page
        .scene_ref(page.root[0])
        .unwrap_or_else(|| panic!("{}", all_text(&page)));
    assert_eq!((scene.world.cells.len(), scene.world.beings.len()), (2, 1));
    assert_eq!(scene.over.len(), 1);
    assert_eq!(scene.over[0].shape, MarkShape::Diamond([2.5, 1.0, 0.5]));
    let Some(Tooltip::Content(small, holder)) = &scene.over[0].tooltip else {
        panic!()
    };
    assert_eq!(small.lock().unwrap().text_of(*holder), "hi");
    assert!(
        matches!(scene.marks[0].shape, MarkShape::Box { min, max, .. } if min == [0.0; 3] && max == [1.0; 3])
    );
    assert_eq!(scene.camera.center, [1.5, 0.5, 0.75]);
    assert!(scene.toolbar.is_some());
}

#[test]
fn blocks_go_away_again() {
    let text = "<GameScene>\n<Block id=\"minecraft:fence\" />\n<Block id=\"minecraft:fence\" x=\"1\" />\n<Block id=\"minecraft:stone\" x=\"2\" />\n\
        <RemoveBlocks id=\"minecraft:stone\" />\n<Nope />\n<Block id=\"nope:x\" /></GameScene>";
    let page = page(text);
    let scene = page.scene_ref(*page.root.last().unwrap()).unwrap();
    assert_eq!(scene.world.cells.len(), 2);
    let text = all_text(&page);
    assert!(
        text.contains("Unknown scene element") && text.contains("Missing block: nope:x"),
        "{text}"
    );
}

#[test]
fn recipes_as_boxes() {
    let stick = || vec![stack("minecraft:stick")];
    let recipe = |id: &str, kind, special, displays, inputs| {
        Arc::new(Recipe {
            id: id.to_owned(),
            kind,
            special,
            displays,
            inputs,
            output: Some(stick()),
        })
    };
    let shaped = Display::Shaped {
        width: 2,
        slots: vec![Some(stick()), None, None, Some(stick())],
    };
    let game = Pretend {
        recipes: vec![
            recipe(
                "minecraft:hot",
                Making::Smelting,
                false,
                Vec::new(),
                vec![stick()],
            ),
            recipe(
                "minecraft:odd",
                Making::Crafting,
                true,
                vec![Display::Shapeless(vec![stick(); 4])],
                Vec::new(),
            ),
            recipe(
                "minecraft:made",
                Making::Crafting,
                false,
                vec![shaped],
                Vec::new(),
            ),
        ],
        ..Pretend::default()
    };
    let titles = |text: &str| all_text(&made(&game, "guideme:x", text).unwrap());
    assert_eq!(
        titles("<RecipeFor id=\"minecraft:stick\" />"),
        "guideme.guidebook.Crafting"
    );
    assert_eq!(
        titles("<Recipe id=\"minecraft:hot\" />"),
        "guideme.guidebook.Smelting"
    );
    assert_eq!(
        titles("<RecipesFor id=\"minecraft:stick\" />"),
        "guideme.guidebook.Smeltingguideme.guidebook.ShapelessCraftingguideme.guidebook.Crafting"
    );
    assert!(
        titles("<Recipe id=\"minecraft:no\" />").starts_with("Couldn't find recipe minecraft:no")
    );
    assert_eq!(
        titles("<Recipe id=\"minecraft:no\" fallbackText=\"none\" />"),
        "none"
    );
    assert_eq!(titles("<RecipesFor id=\"minecraft:coal\" />"), "");
    let quiet = Pretend {
        quiet: true,
        ..Pretend::default()
    };
    assert_eq!(
        all_text(&made(&quiet, "guideme:x", "<RecipeFor id=\"minecraft:stick\" />").unwrap()),
        ""
    );
}

/// A tag that another mod added says something about an item, only in a line of text and only when the item exists.
#[test]
fn a_tag_of_another_mod() {
    crate::api::add_item_text("other:Weight", |item| Text::literal(format!("{item} is light")));
    let says = |text: &str| all_text(&made(&Pretend::default(), "guideme:x", text).unwrap());
    let weight = "<other:Weight id=\"minecraft:stick\" />";
    assert_eq!(says(&format!("A {weight}.")), "A minecraft:stick is light.");
    assert!(says(weight).starts_with("Cannot use MDX tag other:Weight in block context"));
    assert!(says("A <other:Weight id=\"minecraft:missing_thing\" />").contains("Missing item: minecraft:missing_thing"));
    crate::api::add_guide("other:book");
    assert_eq!(crate::api::guides()["other:book"].folder, "guides/other/book");
}

/// `PageCompilerTest`: a page with nearly everything, with only what it needs of the game. Tags that aren't known here
/// become errors on the page.
#[test]
fn what_is_too_much_for_the_original() {
    let game = Pretend::default();
    let crashes = |text: &str| made(&game, "guideme:x", text).is_err();
    assert!(crashes("<a name />"));
    assert!(crashes("a <br clear={1} />"));
    assert!(crashes("a <Row float />"));
    assert!(crashes(
        "<GameScene>\n<Entity id=\"minecraft:pig\" data=\"1\" />\n</GameScene>"
    ));
    assert!(!crashes(
        "<ItemGrid>\n<ItemIcon id=\"minecraft:stick\" />\ntext\n</ItemGrid>"
    ));
}
