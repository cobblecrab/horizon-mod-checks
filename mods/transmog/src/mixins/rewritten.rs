// `/data` on a thing with a changed item keeps its look as the original reads it.
fn rewritten(game: &mut Game<'_>, target: Target, tag: &Tag) -> ::core::ops::ControlFlow<R<()>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    // What is tidy comes back the same, so the second time it goes on.
    match crate::game::lan_crafting::fnr_transmog_menu::tidied(game, tag) {
        Some(tidy) if tidy != *tag => Break(game.apply_entity_nbt(target, tidy)),
        _ => Continue(()),
    }
}
