// See with_places.
fn sky_places(own: &Environment) -> &Environment {
    crate::game::world_gen_snapshot::fnr_litho_sky::with_places().unwrap_or(own)
}
