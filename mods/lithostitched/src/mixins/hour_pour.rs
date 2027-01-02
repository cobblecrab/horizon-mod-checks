// A bucket will be emptied here.
fn hour_pour(
    own: [i32; 3],
    game: &Game<'_>,
) -> [i32; 3] {
    crate::game::world_gen_snapshot::fnr_litho_hours::pours(game, own);
    own
}
