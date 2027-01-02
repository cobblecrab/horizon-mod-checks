fn hour_moon_pass(
    own: usize,
    level: &PassLevel<'_, '_, '_>,
) -> usize {
    crate::game::world_gen_snapshot::fnr_litho_hours::moon(level.l.game, ::mod_lithostitched::atmosphere::looked_at(), own)
}
