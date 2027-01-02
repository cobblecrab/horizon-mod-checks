// What was put in or taken out goes on the camo applicator in the player's hand.
fn applicator_keeps(game: &mut Game<'_>, key: (i32, i32, i32)) -> ::core::ops::ControlFlow<()> {
    if crate::game::lan_crafting::fnr_framedblocks_applicator::stored(game, key) {
        ::core::ops::ControlFlow::Break(())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
