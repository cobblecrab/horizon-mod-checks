// What a structure and the time of day make of the rules here.
fn sky_dimension(facts: &horizon_world::dimension_type::DimensionFacts) -> &horizon_world::dimension_type::DimensionFacts {
    let facts = crate::game::world_gen_snapshot::fnr_litho_sky::dimension(facts);
    crate::game::world_gen_snapshot::fnr_litho_hours::dimension(facts)
}
