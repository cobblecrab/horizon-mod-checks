fn skies_shapes(
    overrides: &mut horizon_world::worldgen::overrides::WorldgenOverrides,
) -> &mut horizon_world::worldgen::overrides::WorldgenOverrides {
    crate::game::world_gen_snapshot::fnr_litho_engine::with_dimension_types(overrides);
    overrides
}
