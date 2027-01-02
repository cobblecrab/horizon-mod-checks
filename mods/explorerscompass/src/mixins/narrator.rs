// Tells Horizon's narrator what `spoken` says is on the screen.
use ::mod_explorerscompass::spoken::{self, What};
use horizon_client::widgets::{self, ListKind, Narratable, Row};

use super::Game;

pub(in crate::game) fn tell(game: &Game<'_>) {
    if game.native_mod_screen.as_deref() != Some(::mod_explorerscompass::ID) {
        return;
    }
    let Some(spoken) = spoken::take(widgets::narrating()) else {
        return;
    };
    widgets::screen_mut(|screen| screen.title = spoken.title.clone());
    let row = |row: Option<(usize, String)>| row.map(|(place, name)| Row::new(place, name));
    let mut parts = spoken.parts;
    // While what the game wrote down is still the last thing.
    parts.sort_by_key(|part| part.what != What::Box);
    for part in parts {
        let rect = part.rect.map(|side| side as f32);
        let narratable = match part.what {
            // The game wrote this one down when it drew the box, the only thing on the screen that it knows.
            What::Box => {
                widgets::last_narratable(|said| {
                    said.key = 1 + part.order as u64;
                    said.order = part.order;
                    said.hovered = Some(part.hovered);
                    said.focused = part.focused;
                });
                continue;
            }
            What::Button => Narratable::button(part.name, rect, true),
            What::List { rows, hovered, selected } => {
                Narratable::list(ListKind::Object, rows, row(hovered), row(selected), rect)
            }
        };
        let narratable =
            narratable.key(1 + part.order as u64).order(part.order).hovered(part.hovered).focused(part.focused);
        widgets::narratable(|| narratable);
    }
}
