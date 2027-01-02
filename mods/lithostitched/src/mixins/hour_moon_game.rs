fn hour_moon_game(
    own: usize,
    level: &FinalizeGame<'_, '_>,
) -> usize {
    crate::game::world_gen_snapshot::fnr_litho_hours::moon(level.game, ::mod_lithostitched::atmosphere::looked_at(), own)
}
