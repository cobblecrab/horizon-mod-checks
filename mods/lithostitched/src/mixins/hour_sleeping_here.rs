fn hour_sleeping_here(
    game: &Game<'_>,
    at: [i32; 3],
) {
    crate::game::world_gen_snapshot::fnr_litho_hours::enter(game, at);
}
