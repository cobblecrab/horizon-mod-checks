// The chunks that arrive next are of a level the game isn't busy with.
fn new_elsewhere(game: &mut Game, dimension: &str) {
    if game.levels.parked_of(dimension).is_some() {
        crate::game::world_gen_snapshot::fnr_litho_waiting::elsewhere(dimension);
    }
}
