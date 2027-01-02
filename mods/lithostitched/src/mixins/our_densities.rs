// Adds this mod's own to the ones the game knows.
fn our_densities(mut types: ModDensityFunctionTypes) -> ModDensityFunctionTypes {
    crate::game::world_gen_snapshot::fnr_litho_types::densities(&mut types);
    types
}
