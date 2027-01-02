// A summoned thing with a changed item keeps its look as the original reads it.
fn summoned(game: &mut Game<'_>, tag: &Tag) -> ::core::ops::ControlFlow<Option<Target>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    // What is tidy comes back the same, so the second time it goes on.
    match crate::game::lan_crafting::fnr_transmog_menu::tidied(game, tag) {
        Some(tidy) if tidy != *tag => Break(game.spawn_entity_from_nbt(tidy)),
        _ => Continue(()),
    }
}
