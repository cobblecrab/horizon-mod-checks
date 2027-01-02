// Half-made land goes to the disk: what waits for it goes there too.
fn save_half_made(game: &mut Game, protos: &[ProtoSave]) {
    if game.remote.is_none() {
        let saved = protos.iter().map(|save| [save.pos.0, save.pos.1]);
        crate::game::world_gen_snapshot::fnr_litho_waiting::save(game.dim.id(), saved);
    }
}
