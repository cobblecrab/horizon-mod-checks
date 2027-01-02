// Asks the game itself first, see `first`.
fn hour_moon_light(
    game: &Game<'_>,
    world: &horizon_client::world::World,
    dimension: Dim,
    at: [f64; 3],
) -> ::core::ops::ControlFlow<Option<f32>> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = game.moon_brightness_at(world, dimension, at);
    ::core::ops::ControlFlow::Break(crate::game::world_gen_snapshot::fnr_litho_hours::moon_light(game, world, at, own))
}
