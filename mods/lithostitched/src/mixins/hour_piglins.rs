// Whether they shake, because they fall ill.
fn hour_piglins(
    game: &mut Game<'_>,
    running: bool,
    own: impl FnOnce(&mut Game<'_>, bool) -> (),
) {
    own(game, running);
    crate::game::world_gen_snapshot::fnr_litho_hours::piglins(game);
}
