// All of it is about this place. See `first`.
fn hour_dispense(
    game: &mut Game<'_>,
    target: Pos,
    stack: &ItemStack,
) -> ::core::ops::ControlFlow<Result<bool>> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let at = [target.0, target.1, target.2];
    crate::game::world_gen_snapshot::fnr_litho_hours::enter(game, at);
    crate::game::world_gen_snapshot::fnr_litho_hours::begin(game, at);
    let done = game.empty_bucket_contents(target, stack);
    crate::game::world_gen_snapshot::fnr_litho_hours::end();
    crate::game::world_gen_snapshot::fnr_litho_hours::leave();
    ::core::ops::ControlFlow::Break(done)
}
