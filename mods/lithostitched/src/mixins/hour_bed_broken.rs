// All of it is about this place. See `first`.
fn hour_bed_broken(
    game: &mut Game<'_>,
    head: [i32; 3],
) -> ::core::ops::ControlFlow<Result<()>> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    crate::game::world_gen_snapshot::fnr_litho_hours::enter(game, head);
    let done = game.destroy_bed_on_use(head);
    crate::game::world_gen_snapshot::fnr_litho_hours::leave();
    ::core::ops::ControlFlow::Break(done)
}
