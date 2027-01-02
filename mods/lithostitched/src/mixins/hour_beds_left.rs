// Each bed that somebody leaves is a place, so they go one by one. See `first`.
fn hour_beds_left(
    game: &mut Game<'_>,
) -> ::core::ops::ControlFlow<()> {
    if game.player_beds.is_empty() || !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let mut kept = Vec::new();
    for (number, bed) in ::core::mem::take(&mut game.player_beds).into_iter().enumerate() {
        if number > 0 {
            crate::game::world_gen_snapshot::fnr_litho_hours::first();
        }
        crate::game::world_gen_snapshot::fnr_litho_hours::enter(game, bed.1);
        game.player_beds = vec![bed];
        game.free_left_beds();
        kept.append(&mut game.player_beds);
        crate::game::world_gen_snapshot::fnr_litho_hours::leave();
    }
    game.player_beds = kept;
    ::core::ops::ControlFlow::Break(())
}
