// A camo applicator's window gets real slots, before anyone hears that it's open.
fn applicator_opens(game: &mut Game<'_>, conn: u32) {
    crate::game::lan_crafting::fnr_framedblocks_applicator::opening(game, conn);
}
