// The clocks went on.
fn hour_clocks(
    own: (),
    game: &Game<'_>,
) -> () {
    crate::game::world_gen_snapshot::fnr_litho_hours::clocks(game);
    own
}
