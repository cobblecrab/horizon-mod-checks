// Asks the game itself first, see `first`.
fn hour_clock_item(
    game: &Game<'_>,
    dimension: &'static str,
) -> ::core::ops::ControlFlow<LevelState> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = game.level_state_now(dimension);
    ::core::ops::ControlFlow::Break({
        let mut own = own;
        crate::game::world_gen_snapshot::fnr_litho_hours::clock_item(game, &mut own.sun_angle, &mut own.moon_phase);
        own
    })
}
