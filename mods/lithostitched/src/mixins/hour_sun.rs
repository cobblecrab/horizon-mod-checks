// Asks the game itself first, see `first`.
fn hour_sun(
    level: &GameLevel<'_>,
    pos: horizon_core::position::BlockPos,
) -> ::core::ops::ControlFlow<f32> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = LevelAccess::sun_angle(level, pos);
    ::core::ops::ControlFlow::Break(crate::game::world_gen_snapshot::fnr_litho_hours::level_sun(level, pos, own))
}
