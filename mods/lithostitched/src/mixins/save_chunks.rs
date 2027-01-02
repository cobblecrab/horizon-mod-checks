// Chunks go to the disk: what they had to wait for is no longer in the list.
fn save_chunks(game: &mut Game) {
    if game.remote.is_none() {
        crate::game::world_gen_snapshot::fnr_litho_waiting::save(game.dim.id(), []);
    }
}
