// Glowstone and the like in the last slot are used up, and the window closes when its applicator is gone.
fn applicator_ticks(game: &mut Game<'_>) {
    crate::game::lan_crafting::fnr_framedblocks_applicator::ticks(game);
}
