fn hour_drip_here(
    game: &Game<'_>,
    at: horizon_core::position::BlockPos,
) {
    crate::game::world_gen_snapshot::fnr_litho_hours::enter(game, [at.x, at.y, at.z]);
}
