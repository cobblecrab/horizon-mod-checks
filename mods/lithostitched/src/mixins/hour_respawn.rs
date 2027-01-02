// All of it is about this place. See `first`.
fn hour_respawn(
    game: &mut Game<'_>,
    config: RespawnConfig,
    consume: bool,
) -> ::core::ops::ControlFlow<Result<Option<(Vec3, f32, f32)>>> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    crate::game::world_gen_snapshot::fnr_litho_hours::enter(game, config.pos);
    let done = game.find_respawn_and_use(config, consume);
    crate::game::world_gen_snapshot::fnr_litho_hours::leave();
    ::core::ops::ControlFlow::Break(done)
}
