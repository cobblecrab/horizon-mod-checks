// Asks the game itself first, see `first`.
fn hour_creaking_at(
    game: &Game<'_>,
    pos: horizon_core::position::BlockPos,
) -> ::core::ops::ControlFlow<bool> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = game.creaking_active_at(pos);
    ::core::ops::ControlFlow::Break(crate::game::world_gen_snapshot::fnr_litho_hours::rule(game, "gameplay/creaking_active", [pos.x, pos.y, pos.z], own))
}
