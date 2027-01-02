# Port: GuideME

- Original: GuideME 26.1.17-beta, NeoForge, https://modrinth.com/mod/guideme
- Licence: LGPL-3.0 / LGPL-3.0 -> publishable, with the source, under the same licence
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, with changes to the game itself
- Scope of this version: everything the original does in the game.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The page reader: Markdown, tags, tables, front matter | `guideme.libs.micromark`, `mdast`, `mdx`, `unist` | B1, B2 |
| From a read page to blocks | `compiler/*`, `document/DefaultStyles`, `document/LytErrorSink` | B3 to B8 |
| The tags in a page | `compiler/tags/*`, `scene/BlockImageTagCompiler`, `scene/ItemImageTagCompiler` | B9 to B24 |
| Links between pages | `compiler/LinkParser`, `compiler/IdUtils`, `PageAnchor` | B7, B105, B106 |
| Layout | `layout/*`, `document/block/*`, `document/block/table/*`, `document/flow/*`, `document/LytPoint`, `LytRect`, `LytSize` | B25 to B29, B110, B111, B114 |
| Colors and styles | `color/*`, `style/*` | B30 |
| Recipes in a page | `document/block/recipes/*`, `RecipeCompiler`, `RecipeTypeMappingSupplier`, `internal/extensions/VanillaRecipes` | B20, B21 |
| What happens under the mouse | `document/interaction/*` | B31, B32 |
| Which guides and pages there are | `Guide`, `GuidePage`, `GuidePageChange`, `Guides`, `PageCollection`, `internal/MutableGuide`, `internal/GuideRegistry`, `internal/GuideReloadListener`, `internal/datadriven/*`, `internal/GuideMetadata` | B33 to B36, B95, B104, B108 |
| Indexes and the tree of pages | `indices/*`, `navigation/*`, `compiler/AnchorIndexer`, `internal/util/NavigationUtil` | B37, B38 |
| Drawing | `render/*`, `ui/*`, `internal/util/*` | B39 to B42 |
| The guide's screen | `internal/screen/*`, `internal/GuidebookText` | B43 to B52, B127, B128 |
| Search | `internal/search/*`, Lucene, `internal/hooks/mixins/LuceneVectorizationMixin` (only makes Lucene quicker) | B53 to B56, B96 to B99, B112, B113 |
| 3D scenes | `scene/*`, `scene/level/*`, `scene/element/*`, `internal/scene/*` | B57 to B67, B101, B102, B109, B115, B117, B119 to B121, B129 |
| Marks in a scene | `scene/annotation/*` | B68 to B71 |
| The guide item | `internal/item/*`, `GuideItemSettings`, `internal/GuideME`, `Guides.createGuideItem` | B72 to B75 |
| Opening a guide from the server | `internal/network/*`, `GuidesCommon`, `internal/GuideMEProxy`, `GuideMEServerProxy`, `GuideMEClientProxy` | B76 |
| The key that opens a guide for an item | `internal/hotkey/*` | B77, B78 |
| Commands | `internal/command/*` | B79 to B84, B107, B122 to B126 |
| Settings | `internal/GuideMEClient` | B85, B86 |
| Recipes on the player's side | `internal/GuideME` (recipe types to send) | B87 |
| For guide writers: pages that change while the game runs, start-up options | `internal/GuideSourceWatcher`, `internal/GuideOnStartup` | B88, B89, B116, B118 |
| For guide writers: a guide as a website | `internal/siteexport/*`, `siteexport/*`, `scene/export/*` | B90 |
| What other mods can do with it | `GuideBuilder`, `extensions/*`, `internal/extensions/DefaultExtensions`, `Guide`, `Guides` | B91 |
| Pictures, sound, texts, model | `assets/guideme` | B92 |
| What the game does for every screen | Minecraft's `Screen` | B93, B94 |
| A program beside the game that makes a website of an exported guide | `internal/web/*` | not needed: nothing in the game starts it. A guide writer runs it by hand with Java, on files that B90 writes |
| Making the language file and models while building the mod | `internal/data/*` | not needed: only used while building the original; what it makes is B92 |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | Reads a page as the original's own library does: headings, lists, quotes, code, tables, links, pictures, tags, crossed out text, front matter. Its mistakes too | observed: original source | `md/` | rule:saved_pages_read_as_in_java played:0.1 both windows, 18 test pages and own ones look the same | done |
| B2 | Front matter is read as YAML by the same rules (SnakeYAML's safe reader): `navigation`, `item_ids`, `categories` and anything of other mods | observed: original source | `page/yaml` | rule:beside_java played:0.1 both windows, 18 test pages and own ones look the same | done |
| B3 | A page with a mistake in its writing becomes a page that says PARSING ERROR, with the place | observed: original source | `guides.rs` | played:0.1 both windows, a page with a mistake | done |
| B4 | Each kind of Markdown becomes the same block with the same margins, colors and sizes | observed: original source | `page/compile.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B5 | A tag that isn't known, or stands where it can't, shows an error in the page with the line and a `~~~^` below it | observed: original source | `page/compile.rs` | played:0.1 both windows, a page of wrong tags | done |
| B6 | Attributes of tags: numbers, yes or no, colors, places, items, blocks with states, components. The same words for what is wrong | observed: original source | `page/attributes.rs` | played:0.1 both windows, a page of wrong tags | done |
| B7 | Links go to a page, a part of a page, or the web; relative to the page, or `namespace:page`. A page that isn't there gives an error | observed: original source | `page/ids.rs` | played:0.1 both windows, every link of a page clicked | done |
| B8 | Pictures come from the guide's folder, PNG and JPEG and what else the original reads | observed: original source | `page/compile.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B9 | `<div>`, `<a>`, `<br>`, `<Color>` | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B10 | `<ItemLink>` shows the item's name and tooltip, and links to its page | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B11 | `<FloatingImage>` stands left or right with the text around it | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B12 | `<Row>` and `<Column>` | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B13 | `<ItemGrid>` with `<ItemIcon>` | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B14 | `<ItemImage>` and `<BlockImage>` | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B15 | `<CategoryIndex>` lists the pages of a category | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B16 | `<SubPages>` lists the pages below one | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B17 | `<CommandLink>` runs a command, and says so in its tooltip | observed: original source | `page/tags.rs` | played:0.1 both windows, clicked | done |
| B18 | `<PlayerName>` and `<KeyBind>` | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B19 | `<OptionalSection>` only shows when a mod is there | observed: original source | `page/tags.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B20 | `<Recipe>`, `<RecipeFor>` and `<RecipesFor>` show recipes; one that isn't there gives an error unless `hideMissingRecipeErrors` is on | observed: original source | `client/recipes.rs`, `page/recipes.rs` | played:0.1 both windows, a page of recipes, also on a server | done |
| B21 | Boxes for crafting (with and without shape), smelting, blasting and smithing. Slots change between the items that fit | observed: original source | `client/recipes.rs`, `page/recipes.rs` | played:0.1 both windows, a page of recipes, also on a server | done |
| B22 | `<GameScene>`: see 3D scenes | observed: original source | `page/scenes.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B23 | Headings and `<a name>` are places a link can go to | observed: original source | `page/links` | played:0.1 both windows, clicked | done |
| B24 | Texts keep their spaces as in HTML, or all of them in code | observed: original source | `layout/flow.rs`, `layout/breaks.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B25 | Text breaks at the same places, with things left and right it flows around, and `<br clear>` | observed: original source | `layout/flow.rs`, `layout/breaks.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B26 | Boxes stand below or beside each other with gaps, align and stretch as in the original | observed: original source | `layout/mod.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B27 | Tables: columns get their width from `width`, else evenly | observed: original source | `layout/mod.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B28 | Lists with numbers or signs, also in each other | observed: original source | `layout/mod.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B29 | Pictures get smaller to fit, never bigger | observed: original source | `layout/mod.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B30 | Colors for light and dark, bold, slanted, underlined, crossed out, size, font | observed: original source | `style.rs`, `color.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B31 | Items show the game's tooltip, others one of their own, with blocks in it | observed: original source | `client/tooltip.rs`, `client/show.rs` | played:0.1 both windows, each kind under the mouse | done |
| B32 | Links light up, click with the guide's own sound, and open web pages after asking | observed: original source | `client/ui.rs`, `mixins/linked.rs` | played:0.1 both windows, links clicked, the question for a website | done |
| B33 | A guide is a file `assets/<ns>/guideme_guides/<name>.json`; its pages are `assets/<any>/guides/<ns>/<name>/**.md` | observed: original source | `client/load.rs` | played:0.1 both windows, a pack with a guide | done |
| B34 | Pages of a language in `_<language>/` replace the others, unless `ignoreTranslatedGuides` is on | observed: original source | `client/load.rs`, `guides.rs` | played:0.1 both windows, a page in German | done |
| B35 | Resource packs can add and replace pages. F3+T reads all again | observed: original source | `client/load.rs` | played:0.1 both windows, a pack with a guide | done |
| B36 | Guides made by files. A guide with the same name made by code gives way to the file | observed: original source | `client/load.rs` | played:0.1 both windows, a pack with a guide | done |
| B37 | The tree of pages from `navigation`: by position, then title. Pages with a parent that isn't there are reported in the log | observed: original source | `guides.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B38 | Which page belongs to an item or category. Two pages for one item are reported | observed: original source | `guides.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B39 | Boxes, their edges and the pictures for light and dark | observed: original source | `client/paint.rs`, `client/brush.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B40 | Slots, big slots, arrows and panels that melt together | observed: original source | `client/paint.rs`, `client/brush.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B41 | Pictures in a page. One that isn't there shows the pink and black squares | observed: original source | `client/paint.rs`, `client/brush.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B42 | Blocks can draw a colored edge or background | observed: original source | `client/paint.rs`, `client/brush.rs` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B43 | The screen: title, line, page, toolbar, and `Content from` below a page of another pack | observed: original source | `client/screen.rs`, `client/ui.rs` | played:0.1 both windows, used by hand | done |
| B44 | It draws one GUI size smaller where that fits (`adaptiveScaling`) | observed: original source | `client/screen.rs` | played:0.1 both windows, GUI sizes 2 and 3 | done |
| B45 | Over the whole width or in the middle (`fullWidthLayout`), with a button | observed: original source | `client/screen.rs`, `client/ui.rs` | played:0.1 both windows, used by hand | done |
| B46 | Back and forward with buttons and the mouse's side buttons, 100 pages for each guide | observed: original source | `client/history.rs` | played:0.1 both windows, used by hand | done |
| B47 | Scrolling with wheel and bar | observed: original source | `client/screen.rs`, `client/ui.rs` | played:0.1 both windows, used by hand | done |
| B48 | A guide opens where it was left, or at its start page | observed: original source | `client/screen.rs`, `client/ui.rs` | played:0.1 both windows, used by hand | done |
| B49 | The list of pages at the left: opens under the mouse, stays open on wide windows, folds and unfolds, and wiggles until it was used once | observed: original source | `client/nav.rs` | played:0.1 both windows, used by hand | done |
| B50 | A page that isn't there says Page not Found | observed: original source | `client/screen.rs`, `client/ui.rs` | played:0.1 both windows, used by hand | done |
| B51 | Closing goes back to the screen it was opened from | observed: original source | `client/ui.rs` | played:0.1 both windows, from the inventory, chat and pause menu | done |
| B52 | The dotted lines and texts of `showDebugGuiOverlays` | observed: original source | `client/show.rs` | played:0.1 both windows, switched on | done |
| B53 | The search page, with its box, icons, titles and a piece of the text with the found words marked | observed: original source | `client/found.rs` | played:0.1 both windows, used by hand | done |
| B54 | Words are cut and shortened by the rules of the page's language, 27 languages | observed: original source | `search/analysis.rs`, `search/snowball`, `search/endings` | rule:beside_java 421,738 texts the same. played:0.1 both windows, used by hand | done |
| B55 | The same results in the same order: titles count more, the last word may be half typed, quotes keep words together, 25 at most | observed: original source | `search/query.rs`, `search/index.rs` | rule:beside_java 11,986 questions the same. played:0.1 both windows, used by hand | done |
| B56 | Pages are added to the search a little each tick | observed: original source | `search/index.rs` | played:0.1 results are there after opening the guide | done |
| B57 | Scenes with blocks, block entities, fluids and entities, seen from a corner without perspective | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B58 | `<Block>` with states and block entity data, `<RemoveBlocks>` | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B59 | `<ImportStructure>` reads `.nbt` and `.snbt` | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B60 | `<Entity>` with data, turned as asked | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B61 | `<IsometricCamera>` with yaw, pitch and roll, and the ready-made views | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B62 | The size of a scene follows from what is in it and its marks | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B63 | Turning with the left button, moving with the right, buttons for closer, further, back and marks | observed: original source | `scene/view.rs` | played:0.1 both windows, turned, moved and pointed at | done |
| B64 | Under the mouse a block gets an outline and its name | observed: original source | `scene/view.rs` | played:0.1 both windows, turned, moved and pointed at | done |
| B65 | Light, shade between blocks, the plains' colors, noon | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B66 | Things that move by themselves keep moving, 20 ticks a second | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B67 | Blocks connect to each other as they stand in the scene | observed: original source | `scene`, `client/stage.rs` | played:0.1 both windows, five pages of scenes | done |
| B68 | `<BoxAnnotation>` and `<BlockAnnotation>`: bars around a box, weaker behind blocks | observed: original source | `scene/mod.rs`, `client/stage.rs` | played:0.1 both windows, a page of marks | done |
| B69 | `<LineAnnotation>` | observed: original source | `scene/mod.rs`, `client/stage.rs` | played:0.1 both windows, a page of marks | done |
| B70 | `<DiamondAnnotation>` | observed: original source | `scene/mod.rs`, `client/stage.rs` | played:0.1 both windows, a page of marks | done |
| B71 | `<BlockAnnotationTemplate>` gives every block of a kind a mark | observed: original source | `scene/mod.rs`, `client/stage.rs` | played:0.1 both windows, a page of marks | done |
| B72 | One item, `guideme:guide`, that keeps which guide it is for in `guideme:guide_id` | observed: original source | `item.rs` | played:0.1 both windows, given and used | done |
| B73 | Its name, tooltip and look come from the guide | observed: original source | `item.rs` | played:0.1 both windows, given and used | done |
| B74 | Using it opens the guide. Without a guide it says No guide id set | observed: original source | `item.rs` | played:0.1 both windows, given and used | done |
| B75 | The item stands in no tab of the creative inventory. `/guideme give` hands it out | observed: original source | `item.rs` | played:0.1 both windows, given and used | done |
| B76 | The server can open a guide for a player, at a page | observed: original source | `network.rs` | played:0.1 on a server of its own | done |
| B77 | Holding G on an item in a menu opens its page, with a bar in the tooltip | observed: original source | `client/hotkey.rs` | played:0.1 both windows, in both inventories and in a guide | done |
| B78 | The key stands in the game's key settings under GuideME | observed: original source | `client/hotkey.rs` | played:0.1 both windows, in both inventories and in a guide | done |
| B79 | `/guideme open` and `/guideme give`, for operators | observed: original source | `commands.rs`, `mixins/offered.rs` | played:0.1 both windows, 10 commands typed, also on a server | done |
| B80 | `/guidemec <guide> open`, for everyone | observed: original source | `commands.rs`, `mixins/offered.rs` | played:0.1 both windows, 10 commands typed, also on a server | done |
| B81 | Both help while typing: guides, pages and parts of pages | observed: original source | `commands.rs`, `mixins/offered.rs` | played:0.1 both windows, 10 commands typed, also on a server | done |
| B82 | `/guideme placeallstructures`, alone in a world | observed: original source | `structures.rs`, `dialog.rs`, `written.rs` | played:0.1 both windows, three buildings loaded and saved, with a stand-in for the file window | done |
| B83 | `/guideme importstructure` asks for a file | observed: original source | `structures.rs`, `dialog.rs`, `written.rs` | played:0.1 both windows, three buildings loaded and saved, with a stand-in for the file window | done |
| B84 | `/guideme exportstructure` saves one, `.nbt` or `.snbt` | observed: original source | `structures.rs`, `dialog.rs`, `written.rs` | played:0.1 both windows, three buildings loaded and saved, with a stand-in for the file window | done |
| B85 | Five settings in `guideme.toml`, with the original's explanations. A wrong one is put right | observed: original source | `settings.rs` | played:0.1 both windows, a wrong file put right | done |
| B86 | The settings page in the mods list is Horizon's own: all five switches on one page, saved at a click. Java has three pages with Undo and Reset. Allowed by D161 | observed: original source, seen in the real game | `config_page.rs` | played:0.1 both windows, a switch clicked | adapted |
| B87 | The server sends the crafting, blasting, smelting and smithing recipes, so that pages can show them | observed: original source | `lib.rs` | played:0.1 both windows, and on a server of its own | done |
| B88 | For guide writers: a folder whose pages, pictures and buildings change in the open game while they are saved. Java switches it on with `-Dguideme.<ns>.<name>.sources=<folder>` when it starts, ours with the same line in `config/guideme-writers.txt`. Allowed by D106 | observed: original source, seen in the real game | `writers.rs`, `client/load.rs`, `client/ui.rs` | played:0.1 both windows, eight changes by a writer looked the same after each, before a world. In a world and as a guest only ours | adapted |
| B89 | For guide writers: a guide that opens and guides that are checked when the game starts, `guideme.showOnStartup` and `guideme.validateAtStartup`, with items and recipes though no world is open. They stand in `config/guideme-writers.txt` too. When the guide can't open, Java closes the game and ours doesn't; nothing we know of leads there. Allowed by D106 | observed: original source, seen in the real game | `writers.rs`, `client/ui.rs`, `mixins/engine.rs` | played:0.1 both windows, the same page and the same lines in the log | adapted |
| B90 | The tool that turns a guide into a website is left out: `/guidemec <guide> export` and `guideme.exportOnStartupAndExit`. The pack owner said yes on 2026-12-29 (map, D106) | observed: original source | none |  | dropped |
| B91 | Other mods add a guide, open it and add tags in a line of text (`src/api.rs`, first used by Powah). Tags as blocks, kinds of recipes, indexes and pictures by code wait for the first mod that adds one (map, D147) | observed: original source | none |  | blocked |
| B92 | The original's own pictures, sound, English texts and model | observed: original source | `assets/guideme` | played:0.1 both windows, 18 test pages and own ones look the same | done |
| B93 | The game stands still while a guide is open, alone in a world | observed: original source | `mixins/pausing.rs`, `mixins/narrating.rs` | played:0.1 the clock stood still, the texts were read out | done |
| B94 | The narrator reads the screen's name and what is chosen | observed: original source | `mixins/pausing.rs`, `mixins/narrating.rs` | played:0.1 the clock stood still, the texts were read out | done |
| B95 | A page that stops the original while it is read only breaks itself: it says PARSING ERROR. In Java the game then switches off all resource packs. Allowed by D106 | observed: original source, seen in the real game | `guides.rs` | played:0.1 both windows, a page with `[bar\\]` | adapted |
| B96 | A search that finds a page with `</B>` in its text shows its results. In Java it says No Results. Allowed by D106 | observed: original source, seen in the real game | `search/highlight.rs` | played:0.1 both windows | adapted |
| B97 | Searching works with the game in Finnish. In Java it finds nothing, or stops the game when a page is in Finnish. Allowed by D106 | observed: original source, seen in the real game | `search/analysis.rs` | played:0.1 both windows | adapted |
| B98 | Searching for `*` finds pages with more than 1024 different words. In Java it says No Results. Allowed by D106 | observed: original source, seen in the real game | `search/query.rs` | played:0.1 both windows | adapted |
| B99 | Results that fit equally well stand in the order of their names. In Java that order changes with each start, and after guides were read again it can differ too. Allowed by D106 | observed: 11,600 questions to both | `search/index.rs` | rule:beside_java | adapted |
| B100 | Closing a guide over a screen that another mod draws by itself leads to the game. In Java it leads back to that screen. Allowed by D106 | observed: original source | `client/ui.rs` |  | adapted |
| B101 | A scene shows everything Java shows there: 88 kinds of living things as they stand, their light, armour and elytra, boats, minecarts, item frames with maps, armor stands, dropped items, lightning, and the shine of enchanted items. In Java that shine is there in some starts of the game and missing in others; ours always has it | observed: original source, seen in the real game | `client/stage.rs`, `mixins/engine.rs` | played:0.1 both windows, 18 pages with all of them | done |
| B102 | Large items are sharp, where Java blows up a small picture. The stars of an End portal are bigger, and an End gateway has one more layer of them. Allowed by D106 | observed: original source, seen in the real game | `client/stage.rs`, `client/paint.rs` | played:0.1 both windows | adapted |
| B103 | On Linux the file window comes from zenity, kdialog, matedialog, shellementary, qarma or yad. Java also tries older programs. Allowed by D106 | observed: source of tiny file dialogs 3.19.3 | `dialog.rs` |  | adapted |
| B104 | A guide's file may have notes, single quotes and words without quotes, as Gson reads it | observed: original source | `lenient.rs` | rule:as_gson_reads 200,000 texts the same. played:0.1 a pack with a guide | done |
| B105 | A link to a place on the same page, `[x](#place)`, goes there. In Java it says "Page does not exist". Allowed by D106 | observed: original source, seen in the real game | `page/ids.rs` | played:0.1 our window, and the mistake in both | adapted |
| B106 | A link that can't be read, such as one with a space in it, only breaks that link. In Java the page doesn't open. Allowed by D106 | observed: original source, seen in the real game | `page/ids.rs`, `page/compile.rs`, `page/scenes.rs` | played:0.1 our window, and the mistake in both | adapted |
| B107 | Giving a guide to several players says "Gave 1 [name] to 3 players". In Java the words for one player are used. Allowed by D106 | observed: original source | `commands.rs` | played:0.1 our window with a second player | adapted |
| B108 | A guide's own colors show the one for light. In Java the two are swapped. Allowed by D106 | observed: original source, seen in the real game | `client/load.rs` | played:0.1 our window, and the mistake in both | adapted |
| B109 | The buttons beside a 3D scene say what they do. In Java they have the words but never show them. Allowed by D106 | observed: original source | `client/show.rs` | played:0.1 our window, and the mistake in both | adapted |
| B110 | A picture inside a link can be clicked. In Java it can't. Allowed by D106 | observed: original source, seen in the real game | `layout/tree.rs` | played:0.1 our window, and the mistake in both | adapted |
| B111 | Code keeps its empty lines. In Java they are gone. Allowed by D106 | observed: original source, seen in the real game | `layout/flow.rs` | played:0.1 our window, and the mistake in both | adapted |
| B112 | The search tells the narrator "GuideME Guidebook Search". In Java it says "AE2 Guidebook Search" in every guide. Allowed by D106 | observed: original source | `client/show.rs` | played:0.1 what the narrator was asked to say | adapted |
| B113 | Small words such as "the", "of" and "and" are left out of a search. In Java one of them makes the whole search say No Results. Allowed by D106 | observed: original source, seen in the real game | `search/query.rs`, `search/index.rs` | played:0.1 our window, and the mistake in both | adapted |
| B114 | Every line of code has the whole width of its box. In Java the box gets narrower with each line. Allowed by D106 | observed: original source, seen in the real game | `layout/flow.rs` | played:0.1 both windows | adapted |
| B115 | Living things in a scene stand still in the middle of their first step. In Java they jump back and forth between poses, up to 20 times a second. The book on an enchanting table does so too, by less than one dot. Allowed by D106 | observed: original source, seen in the real game | `mixins/engine.rs` | played:0.1 both windows | adapted |
| B116 | When a writer's folder doesn't exist the log says so, and the guide works without it. In Java that switches off all resource packs. Allowed by D106 | observed: original source, seen in the real game | `client/load.rs` | played:0.1 both windows | adapted |
| B117 | A goat in a scene looks forward. In Java its head points over its back. Allowed by D106 | observed: original source, seen in the real game | `mixins/engine.rs` | played:0.1 our window, and the mistake in both | adapted |
| B118 | When a translated page is deleted from a writer's folder, the page in the guide's own language shows again. In Java the page is gone until the files are read again. Allowed by D106 | observed: original source, seen in the real game | `writers.rs` | rule:pages_change_as_in_java a writer's changes. played:0.1 our window, and the mistake in both | adapted |
| B119 | Armour, a saddle or a harness that lies right on an animal's skin is whole in a scene. In Java parts of it are missing there, such as a horse's chest plate and a strider's saddle. Allowed by D106 | observed: original source, seen in the real game | `mixins/engine.rs` | played:0.1 both windows, horses, nautiluses and a strider | adapted |
| B120 | Water, lava, fire, magma, End portals and the shine of enchanted things move in a scene, also while the game stands still behind the guide | observed: original source, seen in the real game | `mixins/moving.rs`, `mixins/staged.rs` | played:0.1 both windows, two pictures a moment apart | done |
| B121 | What living things wear in a scene is as in Java: patterns on armour (trims), a wolf's armour, and the shine of enchanted armour, horse armour and saddles, also when only the item itself says that it shines | observed: original source, seen in the real game | `mixins/engine.rs`, `mixins/trims.rs` | played:0.1 both windows, 22 animals and people, and trims at the title screen in ours | done |
| B122 | What a command counts, for `execute store` and command blocks: `/guideme give` the number of players, both ways of opening 0. The three building commands 0, and `placeallstructures` 1 for a guide that isn't there | observed: original source, seen in the real game | `commands.rs`, `mixins/counted.rs` | played:0.1 both games beside each other, `how many a command counts`, `from a command block` , the building commands in both windows | done |
| B123 | The red text below a page typed wrong begins where Java's does: at what is behind the page, or at the wrong letter in its place | observed: original source, seen in the real game | `commands.rs`, `mixins/pointed.rs` | played:0.1 both games beside each other, `a page that is typed wrong`, `what is typed wrong` | done |
| B124 | Other commands know a guide in an item: `/give` keeps it as Java writes it and refuses a name that can't be, `/clear` and `execute if items` find it | observed: original source, seen in the real game | `item.rs`, `mixins/given.rs`, `mixins/named.rs`, `mixins/pointed.rs` | played:0.1 both games beside each other, `what commands know of a guide in an item`, `an item with a guide that can't be` | done |
| B125 | `/clear` and `execute if items` with a guide name that can't be, such as `a:b:c`: Java refuses the command, ours finds nothing. Horizon doesn't ask a mod there. Allowed by D106 | observed: seen in the real game | none | played:0.1 `/clear` and `execute if items` typed in both games. The command file is only read in Horizon's code | adapted |
| B126 | With Horizon's regions on, a command reaches players in every region, as Horizon's own `/give` does. Giving a guide to players in several regions writes one line for each region, Java writes one. A command with two names, such as `/execute at Bert run guideme give Cleo`, finds nobody when they are far apart. Allowed by D106 | observed: the first seen beside Java and beside Horizon's `/give`, the second read in Horizon's code | `commands.rs`, mixins `about_whom`, `sent_along`, `only_here` | played:0.1 `/guideme open` and `/guideme give` with regions, also with a player in the Nether. Two names in one command: NOT TESTED | adapted |
| B127 | What is typed on a sign after a guide opened over it and closed again is saved, for who plays alone or hosts the world. In Java the sign was given up when the guide opened, so those words are gone later. On a server both lose them. Allowed by D106 | observed: seen in the real game, its log says "tried to change non-editable sign" | mixin `aside` | played:0.1 both windows | adapted |
| B128 | A guide that opens over a book, a lectern, a sign, the advancements, the statistics, the settings, a command block or a dialog gives that screen back when it closes, with its page and what was typed. What was on a sign is sent when the guide opens. When the server closes a lectern, the guide closes too | observed: original source, seen in the real game | `client/aside.rs`, `client/ui.rs`, mixin `aside` | played:0.1 our window, alone and with a second player who joined. The lectern, the sign and the advancements also in Java's window. A link's question: NOT TESTED | done |
| B129 | The buttons beside a 3D scene stop at the line under the title when the page is scrolled. In Java they slide over the bar with the title. Allowed by D106 | observed: seen in the real game | `client/stage.rs` | played:0.1 both windows | adapted |

## Libraries

| Library | What the original uses it for | Decision and reason |
|---|---|---|
| micromark, mdast, MDX (inside GuideME) | Reading pages | Own code from theirs, `md/`. The `markdown` crate reads 4,248 of 21,406 pages differently |
| SnakeYAML 1.33 | The lines above a page | Own code from theirs, `page/yaml`. The rules of YAML 1.1 as SnakeYAML bends them, which no crate has |
| Lucene 10.3.2 | Searching | Own code from theirs, `search/`. The words of 27 languages and the order of results have to be the same |
| Gson 2.13.2 | A guide's file | Own code with the same answers, `lenient.rs`: Gson takes far more than JSON |
| tiny file dialogs 3.19.3 | The window to pick a file | Own code from theirs, `dialog.rs`. It asks the computer's own window |
| JOML, fastutil | 3D arithmetic, the order of blocks in a scene | Own code with the same answers, `scene/` |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B57 to B71 | A scene with water, shadows in corners, marks and a camera turned to its side | `SubmitNodeCollector`, `PictureInPictureRenderer` | not asked |
| B51, B100 | A mod's screen over any other screen | `Minecraft.setScreen` | not asked |
| B81 | What the player's own game offers for an argument of a server's command | `ArgumentType.listSuggestions` | not asked |
| B93, B94 | A mod's screen that lets the game stand still and that the narrator reads | `Screen.isPauseScreen`, `Screen.narrationEnabled` | not asked |
| B82 to B84 | Asking the engine for structures, data and other dimensions | `StructureTemplate`, `CommandSourceStack` | not asked |
| B73 | An item's look that is only known when files are read | `ItemModel` | not asked |
| B122 | The number that a mod's command counts | `Command.run` gives it back | not asked |
| B124, B125 | Whether a searched value of a mod's own data can be | `DataComponentType.codec` | not asked |
| B91 | Which mod a file in `assets` comes from. The line below a page names the mod whose folder it lies in. Java names the mod that brought it, which only differs when a mod puts a page in another mod's folder. No mod we know does | `Resource.sourcePackId` | not asked |

## Speed and threads

Nothing was measured yet. A server only does work when one of the commands is typed or a player joins. Guides are read once when the
game starts and after F3+T, on the thread that Horizon reads files on. The pages are added to the search a little in each tick, as in Java.
A page is laid out once, and again only when the window changes. Everything of the screen belongs to the player's own game and one thread.
The commands for buildings run between two ticks, as in Java, so a very big building stops the game for a moment there too.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| The mixins and the module fit one Horizon build only | The build must be kept, or they are checked again on the next one |
| B91 | A mod that adds its own blocks, recipes or indexes to guides can't be finished |
