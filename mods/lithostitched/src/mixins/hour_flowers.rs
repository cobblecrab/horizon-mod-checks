// Asks the game itself first, see `first`.
fn hour_flowers(
    level: &GameLevel<'_>,
    pos: horizon_core::position::BlockPos,
) -> ::core::ops::ControlFlow<Option<bool>> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = LevelAccess::eyeblossom_open(level, pos);
    ::core::ops::ControlFlow::Break(crate::game::world_gen_snapshot::fnr_litho_hours::level_flowers(level, pos, own))
}
