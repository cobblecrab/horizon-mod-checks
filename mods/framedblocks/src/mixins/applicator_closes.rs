// What is left in the last slot goes back to the player.
fn applicator_closes(game: &mut Game<'_>, conn: u32, key: (i32, i32, i32)) {
    crate::game::lan_crafting::fnr_framedblocks_applicator::closing(game, conn, key);
}
