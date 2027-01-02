// Asks the game itself first, see `first`.
fn hour_asked(
    game: &Game<'_>,
    level: LevelRef,
    attribute: &str,
    at: [f64; 3],
) -> ::core::ops::ControlFlow<Option<EnvironmentAttribute>> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = game.level_environment_at(level, attribute, at);
    ::core::ops::ControlFlow::Break(match game.native_level_read_world(level) {
        Some(world) => crate::game::world_gen_snapshot::fnr_litho_hours::any(game, world, attribute, at, own),
        None => own,
    })
}
