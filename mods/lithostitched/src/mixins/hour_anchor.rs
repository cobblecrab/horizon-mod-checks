// Asks the game itself first, see `first`.
fn hour_anchor(
    game: &Game<'_>,
    at: [i32; 3],
) -> ::core::ops::ControlFlow<bool> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = game.anchor_works_at(at);
    ::core::ops::ControlFlow::Break(crate::game::world_gen_snapshot::fnr_litho_hours::rule(game, "gameplay/respawn_anchor_works", at, own))
}
