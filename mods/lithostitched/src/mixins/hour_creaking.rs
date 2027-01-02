// Asks the game itself first, see `first`.
fn hour_creaking(
    level: &GameLevel<'_>,
    pos: horizon_core::position::BlockPos,
) -> ::core::ops::ControlFlow<Option<bool>> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = LevelAccess::creaking_active(level, pos);
    ::core::ops::ControlFlow::Break(crate::game::world_gen_snapshot::fnr_litho_hours::level_creaking(level, pos, own))
}
