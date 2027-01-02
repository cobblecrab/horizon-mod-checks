//! What each tag puts on the page: the original's `compiler/tags`.
use super::attributes::{plain, plain_or};
use super::compile::{Compiler, Crash, Done, ITALIC, Parent, Sink, part, source};
use crate::color::{Color, Name};
use crate::guides::{Entry, by_units};
use crate::layout::rect::Sides;
use crate::layout::tree::{
    Anchor, Block, BlockId, Float, Kind, Link, Owner, PieceKind, Place, Shape, Slot, Tooltip,
};
use crate::md::Node;
use crate::style::{PLAIN, Style};
use mod_api::{ItemStack, Text};

/// `GuidebookText`: a text of this mod.
pub fn words(name: &str) -> Text {
    Text::translate(format!("guideme.guidebook.{name}"), Vec::new())
}

const PLACES: [(&str, Place); 3] = [
    ("start", Place::Start),
    ("center", Place::Center),
    ("end", Place::End),
];

/// What a tooltip of an item is. Air has none.
fn item_tooltip(stack: Option<ItemStack>) -> Option<Tooltip> {
    stack.map(Tooltip::Item)
}

impl Compiler<'_> {
    /// A tag on its own lines. False when nobody knows it.
    pub fn block_tag(&mut self, name: Option<&str>, node: &Node, parent: Parent<'_>) -> Done<bool> {
        let Some(name) = name else { return Ok(false) };
        if name == "div" {
            self.blocks(&node.children, parent)?;
            return Ok(true);
        }
        if self.big_tag(name, node, parent)? {
            return Ok(true);
        }
        if crate::api::item_text(name).is_some() {
            let text = format!("Cannot use MDX tag {name} in block context");
            self.wrong(Sink::Blocks(parent), &text, node)?;
            return Ok(true);
        }
        if !is_small(name) {
            return Ok(false);
        }
        let paragraph = self.out.block(Block::text());
        self.small_tag(name, node, Owner::Block(paragraph))?;
        self.append(parent, paragraph)?;
        Ok(true)
    }

    /// A tag in a line of text.
    pub fn inline_tag(&mut self, name: Option<&str>, node: &Node, owner: Owner) -> Done<bool> {
        let Some(name) = name else { return Ok(false) };
        if name == "div" {
            self.error(owner, "Cannot use MDX tag div in flow context", node);
            return Ok(true);
        }
        if let Some(text) = crate::api::item_text(name) {
            if let Some(item) = self.item_id(Sink::Text(owner), node)? {
                self.game_text(owner, &text(&item));
            }
            return Ok(true);
        }
        if is_small(name) {
            self.small_tag(name, node, owner)?;
            return Ok(true);
        }
        self.big_tag(name, node, Parent::Line(owner, node))
    }

    /// The tags that are a `BlockTagCompiler`.
    fn big_tag(&mut self, name: &str, node: &Node, parent: Parent<'_>) -> Done<bool> {
        match name {
            "Row" | "Column" => self.boxed(name == "Row", node, parent)?,
            "CategoryIndex" => self.category(node, parent)?,
            "SubPages" => self.sub_pages(node, parent)?,
            "ItemGrid" => self.item_grid(node, parent)?,
            "ItemImage" => self.item_image(node, parent)?,
            "OptionalSection" => self.optional(node, parent)?,
            "Recipe" => self.recipe(node, parent)?,
            "RecipeFor" => self.recipe_for(node, parent)?,
            "RecipesFor" => self.recipes_for(node, parent)?,
            "BlockImage" => self.block_image(node, parent)?,
            "GameScene" => self.game_scene(node, parent)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The tags that are a `FlowTagCompiler`.
    fn small_tag(&mut self, name: &str, node: &Node, owner: Owner) -> Done {
        match name {
            "a" => self.anchor(node, owner),
            "br" => self.line_break(node, owner),
            "Color" => self.colored(node, owner),
            "CommandLink" => self.command(node, owner),
            "FloatingImage" => self.floating_image(node, owner),
            "ItemLink" => self.item_link(node, owner),
            "KeyBind" => self.key(node, owner),
            _ => {
                let name = self.game.player();
                self.out.text(owner, name);
                Ok(())
            }
        }
    }

    fn anchor(&mut self, node: &Node, owner: Owner) -> Done {
        let name = plain_or(node, "name", "")?;
        if !name.is_empty() {
            self.out.piece(
                owner,
                PieceKind::Anchor {
                    name: name.to_owned(),
                    y: 0,
                },
            );
        }
        let address = plain_or(node, "href", "")?;
        let title = plain_or(node, "title", "")?;
        if address.is_empty() && title.is_empty() {
            return self.texts(&node.children, owner);
        }
        let link = self.link(address, title, owner, node)?;
        self.texts(&node.children, Owner::Piece(link))?;
        self.out.give(owner, link);
        Ok(())
    }

    fn line_break(&mut self, node: &Node, owner: Owner) -> Done {
        let (left, right) = match plain_or(node, "clear", "none")? {
            "left" => (true, false),
            "right" => (false, true),
            "all" => (true, true),
            "none" => (false, false),
            _ => {
                self.error(owner, "Invalid 'clear' attribute", node);
                (false, false)
            }
        };
        self.out.piece(
            owner,
            PieceKind::Break {
                clear_left: left,
                clear_right: right,
            },
        );
        Ok(())
    }

    fn colored(&mut self, node: &Node, owner: Owner) -> Done {
        let sink = Sink::Text(owner);
        let color = if let Some(id) = self.string(sink, node, "id")? {
            match self.named_color(&id) {
                Some(color) => color,
                None => return self.wrong(sink, "Cannot resolve symbolic color", node),
            }
        } else if self.has(node, "color")? {
            match self.color(sink, node, "color", None)? {
                Some(color) => color,
                None => return self.wrong(sink, "Malformed color value", node),
            }
        } else {
            return self.wrong(sink, "Must either specify 'id' or 'color' attribute", node);
        };
        let span = self.out.span(
            owner,
            Style {
                color: Some(color),
                ..PLAIN
            },
        );
        self.texts(&node.children, Owner::Piece(span))
    }

    /// `hasAttribute`.
    fn has(&self, node: &Node, name: &str) -> Done<bool> {
        match plain(node, name) {
            Ok(None) => {}
            _ => return Ok(true),
        }
        Ok(node.tag().is_some_and(|tag| {
            tag.attributes.iter().any(|attribute| matches!(attribute, crate::md::Attribute::Named { name: own, .. } if own == name))
        }))
    }

    /// `SymbolicColorResolver.resolve`.
    fn named_color(&self, id: &str) -> Option<Color> {
        if let Some(name) = Name::find(id) {
            return Some(Color::Named(name));
        }
        let id = super::ids::resolve(id, super::ids::namespace(self.page)).ok()?;
        self.guide.colors.get(&id).copied()
    }

    fn command(&mut self, node: &Node, owner: Owner) -> Done {
        let sink = Sink::Text(owner);
        let command = plain_or(node, "command", "")?;
        if command.is_empty() {
            return self.wrong(sink, "command attribute is required", node);
        }
        let Some(sent) = command.strip_prefix('/') else {
            return self.wrong(sink, "command must start with /", node);
        };
        let close = self.boolean(sink, node, "close", false)?;
        let title = plain_or(node, "title", "")?;
        let mut lines = Vec::new();
        if !title.is_empty() {
            lines.push(Text::literal(title));
        }
        let short = if command.encode_utf16().count() > 25 {
            format!("{}...", part(command, 0, 25))
        } else {
            command.to_owned()
        };
        for mut line in [words("RunsCommand"), Text::literal(short)] {
            line.style.color = Some("dark_gray".to_owned());
            lines.push(line);
        }
        let link = Link::Command {
            command: sent.to_owned(),
            close,
        };
        let link = self.out.loose_link(Some(Tooltip::Lines(lines)), link);
        self.texts(&node.children, Owner::Piece(link))?;
        self.out.give(owner, link);
        Ok(())
    }

    fn floating_image(&mut self, node: &Node, owner: Owner) -> Done {
        let address = plain(node, "src")?;
        let align = plain_or(node, "align", "left")?;
        let title = plain(node, "title")?.map(str::to_owned);
        let address = address.ok_or_else(|| Crash("FloatingImage without src".to_owned()))?;
        let picture = self.picture(address, title)?;
        let mut block = Block::new(Kind::Picture(picture));
        let float = match align {
            "left" => Float::Left,
            "right" => Float::Right,
            _ => {
                self.error(owner, "Invalid align. Must be left or right.", node);
                return Ok(());
            }
        };
        let (left, right) = if float == Float::Left { (0, 5) } else { (5, 0) };
        block.margin = Sides {
            left,
            top: 0,
            right,
            bottom: 5,
        };
        let block = self.out.block(block);
        self.out.piece(owner, PieceKind::Block { block, float });
        Ok(())
    }

    fn item_link(&mut self, node: &Node, owner: Owner) -> Done {
        let sink = Sink::Text(owner);
        let fallback = self.string(sink, node, "fallback")?;
        let item = if fallback.is_some() {
            self.maybe_item(sink, node)?
        } else {
            self.item(sink, node)?
        };
        let Some((id, stack)) = item else {
            if let Some(fallback) = fallback {
                let span = self.out.span(owner, ITALIC);
                self.out.text(Owner::Piece(span), fallback);
            }
            return Ok(());
        };
        let namespace = |id| super::ids::namespace(id);
        let foreign = namespace(id.as_str()) != namespace(self.page);
        let optional = self.boolean(sink, node, "optional", foreign)?;
        let target = self.guide.about(&id).cloned();
        if target.is_none() && !optional {
            self.error(owner, &format!("No page found for item {id}"), node);
            return Ok(());
        }
        let name = stack.as_ref().map_or_else(
            || Text::translate("block.minecraft.air", Vec::new()),
            |stack| self.game.item_name(stack),
        );
        let tooltip = item_tooltip(stack);
        // A page doesn't link to itself.
        match target.filter(|target| target.place.is_some() || *target.page != *self.page) {
            Some(target) => {
                let link = self.out.loose_link(tooltip, Link::Page(target));
                self.game_text(Owner::Piece(link), &name);
                self.out.give(owner, link);
            }
            None => {
                let span = self.out.span(owner, ITALIC);
                self.game_text(Owner::Piece(span), &name);
                if let PieceKind::Span { tooltip: own, .. } = &mut self.out[span].kind {
                    *own = tooltip;
                }
            }
        }
        Ok(())
    }

    fn key(&mut self, node: &Node, owner: Owner) -> Done {
        let Some(id) = plain(node, "id")? else {
            return self.wrong(Sink::Text(owner), "Attribute id is required.", node);
        };
        let Some(key) = self.game.key(id) else {
            return self.wrong(
                Sink::Text(owner),
                "No key mapping with this id was found.",
                node,
            );
        };
        self.game_text(owner, &key);
        Ok(())
    }

    fn boxed(&mut self, row: bool, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let gap = self.int(sink, node, "gap", 5)?;
        let place = self.one_of(sink, node, "alignItems", &PLACES)?;
        let full_width = self.boolean(sink, node, "fullWidth", false)?;
        let shape = if row {
            Shape::Row { wrap: true }
        } else {
            Shape::Column
        };
        let holder = self.out.block(Block {
            full_width,
            ..Block::holder(shape)
        });
        if let Some(holder) = self.out.holder_mut(holder) {
            (holder.gap, holder.place) = (gap, place);
        }
        self.blocks(&node.children, Parent::In(holder))?;
        self.append(parent, holder)
    }

    fn bare_list(&mut self) -> BlockId {
        self.out.block(Block::holder(Shape::List {
            ordered: false,
            start: 0,
        }))
    }

    fn category(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let Some(name) = plain(node, "category")? else {
            return self.wrong(Sink::Blocks(parent), "Missing category", node);
        };
        let list = self.bare_list();
        for target in self.guide.category(name) {
            let navigation = self
                .guide
                .page(&target.page)
                .and_then(|page| page.front.navigation.as_ref());
            let title = navigation
                .ok_or_else(|| Crash(format!("{} has a category but no title", target.page)))?
                .title
                .clone();
            let line = self.page_line(target.clone(), &title);
            let item = self.out.block(Block::holder(Shape::ListItem));
            self.out.append(Some(item), line);
            self.out.append(Some(list), item);
        }
        self.append(parent, list)
    }

    /// A line that is a link to a page.
    fn page_line(&mut self, target: Anchor, title: &str) -> BlockId {
        let line = self.out.block(Block::text());
        let link = self.out.loose_link(None, Link::Page(target));
        self.out.text(Owner::Piece(link), title);
        self.out.give(Owner::Block(line), link);
        line
    }

    fn sub_pages(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let id = plain(node, "id")?;
        let icons = self.boolean(sink, node, "icons", false)?;
        let alphabetical = self.boolean(sink, node, "alphabetical", false)?;
        let mut pages: Vec<&Entry> = if id == Some("") {
            self.guide.navigation.roots.iter().collect()
        } else {
            let page = id.map_or(Ok(self.page.to_owned()), |id| {
                super::ids::resolve(id, super::ids::namespace(self.page))
            });
            let Ok(page) = page else {
                return self.wrong(sink, "Invalid id", node);
            };
            let Some(entry) = self.guide.navigation.find(&page) else {
                return self.wrong(
                    sink,
                    &format!("Couldn't find page {page} in the navigation tree"),
                    node,
                );
            };
            entry.children.iter().collect()
        };
        if alphabetical {
            pages.sort_by(|a, b| by_units(&a.title, &b.title));
        }
        let list = self.bare_list();
        for page in pages {
            let mut line = self.page_line(Anchor::page(page.page.clone()), &page.title);
            if icons && let Some(icon) = &page.icon {
                let row = self.out.block(Block::holder(Shape::Row { wrap: true }));
                if let Some(row) = self.out.holder_mut(row) {
                    row.place = Place::Center;
                }
                let icon = self.game.icon(icon);
                let icon = self.out.block(Block::new(Kind::Item(icon, 1.0)));
                self.out.append(Some(row), icon);
                self.out.append(Some(row), line);
                line = row;
            }
            let item = self.out.block(Block::holder(Shape::ListItem));
            self.out.append(Some(item), line);
            self.out.append(Some(list), item);
        }
        self.append(parent, list)
    }

    fn item_grid(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let grid = self.out.block(Block::holder(Shape::ItemGrid));
        if let Some(grid) = self.out.holder_mut(grid) {
            grid.padding = Sides::all(5);
        }
        for child in &node.children {
            if child
                .tag()
                .is_none_or(|tag| tag.name.as_deref() != Some("ItemIcon"))
            {
                self.wrong(sink, "Unsupported child-element in ItemGrid", child)?;
                continue;
            }
            if let Some((_, stack)) = self.item(sink, child)? {
                let slot = Slot {
                    stacks: stack.into_iter().collect(),
                    large: false,
                };
                let slot = self.out.block(Block::new(Kind::Slot(slot)));
                self.out.append(Some(grid), slot);
            }
        }
        self.append(parent, grid)
    }

    fn item_image(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let item = self.item(sink, node)?;
        let scale = self.float(sink, node, "scale", 1.0)?;
        let Some((_, stack)) = item else {
            return Ok(());
        };
        let image = self.out.block(Block::new(Kind::Item(stack, scale)));
        self.append(parent, image)
    }

    fn optional(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let Some(id) = self.string(sink, node, "modId")? else {
            return self.wrong(sink, "Missing modId attribute.", node);
        };
        let shown = match id.strip_prefix('!') {
            Some(id) => !self.game.has_mod(id),
            None => self.game.has_mod(&id),
        };
        if shown {
            self.blocks(&node.children, parent)
        } else {
            Ok(())
        }
    }

    /// Puts a block on the page that says where it comes from.
    pub fn append_from(&mut self, parent: Parent<'_>, block: BlockId, node: &Node) -> Done {
        self.out[block].source = source(node);
        self.append(parent, block)
    }
}

fn is_small(name: &str) -> bool {
    matches!(
        name,
        "a" | "br"
            | "Color"
            | "CommandLink"
            | "FloatingImage"
            | "ItemLink"
            | "KeyBind"
            | "PlayerName"
    )
}
