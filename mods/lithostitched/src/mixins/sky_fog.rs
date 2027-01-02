fn sky_fog(
    tables: &horizon_client::fog::FogTables,
    state: &horizon_client::fog::FogState,
    input: &FogInputs<'_>,
    own: impl FnOnce(&horizon_client::fog::FogTables, &horizon_client::fog::FogState, &FogInputs<'_>) -> FogData,
) -> FogData {
    let input = FogInputs { water_fog_color: crate::game::world_gen_snapshot::fnr_litho_sky::water_colour(input.water_fog_color), ..*input };
    crate::game::world_gen_snapshot::fnr_litho_sky::fog(own(tables, state, &input), &input)
}
