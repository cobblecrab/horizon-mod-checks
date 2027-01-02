fn hour_sleeping_done(
    own: bool,
) -> bool {
    crate::game::world_gen_snapshot::fnr_litho_hours::leave();
    own
}
