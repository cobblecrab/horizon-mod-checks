// Raids and patrols.
fn hour_rule(
    game: &Game<'_>,
    key: &str,
    at: [i32; 3],
) -> ::core::ops::ControlFlow<bool> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = game.gameplay_attribute(key, at);
    ::core::ops::ControlFlow::Break(crate::game::world_gen_snapshot::fnr_litho_hours::rule(game, key, at, own))
}
