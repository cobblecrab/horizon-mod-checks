// A chunk that was finished when nobody was near it any more goes to the disk without what waits for it.
fn save_unseen(game: &mut Game, chunk: &Chunk) {
    crate::game::world_gen_snapshot::fnr_litho_waiting::finished(game.dim.id(), chunk.x, chunk.z);
}
