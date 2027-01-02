//! What a search found, as a page: `GuideSearchScreen.search`.
use super::load::Guides;
use crate::color::{Color, Name};
use crate::guides::Icon;
use crate::layout::rect::Sides;
use crate::layout::tree::{Anchor, Block, Border, Document, Kind, Link, Owner, Place, Shape};
use crate::page::game::Game;
use crate::search::index::Found;
use crate::style;

pub fn page(guides: &Guides, guide: &str, found: Vec<Found>, game: &dyn Game) -> Document {
    let mut out = Document::default();
    let Some(guide) = guides.all.get(guide) else {
        return out;
    };
    for found in found {
        let Some(page) = guide.page(&found.page) else {
            say!(
                "[guideme] Search index produced page {} in guide {}, which couldn't be found.",
                found.page, guide.id
            );
            continue;
        };
        let mut row = Block::holder(Shape::Row { wrap: true });
        if let Kind::Box(holder) = &mut row.kind {
            holder.gap = 5;
            holder.place = Place::Center;
        }
        row.full_width = true;
        row.border = Border {
            color: Color::Named(Name::TableBorder),
            width: Sides {
                bottom: 1,
                ..Sides::default()
            },
        };
        let row = out.block(row);

        let navigation = page.front.navigation.as_ref();
        let icon = navigation.and_then(|navigation| {
            let item = navigation.icon.clone()?;
            if !game.is_item(&item) {
                say!(
                    "[guideme] Couldn't find icon {item} for icon of page {}",
                    page.told()
                );
                return None;
            }
            game.icon(&Icon {
                item,
                components: navigation.icon_components.clone(),
            })
        });
        let picture = out.block(Block::new(Kind::Item(icon, 1.0)));
        out.append(Some(row), picture);

        let mut words = Block::text();
        if let Kind::Text(flow) = &mut words.kind {
            flow.padding.top = 2;
            flow.padding.bottom = 2;
        }
        let words = out.block(words);
        let link = out.loose_link(None, Link::Page(Anchor::page(found.page)));
        out.give(Owner::Block(words), link);
        out.text(Owner::Piece(link), found.title);
        out.line_break(Owner::Block(words));
        let piece = out.span(Owner::Block(words), style::PLAIN);
        for (text, marked) in found.piece {
            if marked {
                let span = out.span(Owner::Piece(piece), style::SEARCH_HIGHLIGHT);
                out.text(Owner::Piece(span), text);
            } else {
                out.text(Owner::Piece(piece), text);
            }
        }
        out.append(Some(row), words);
        out.append(None, row);
    }
    out
}
