// Adds this mod's own to the ones the game knows.
fn our_structures(
    mut types: horizon_world::worldgen::structure::mod_types::ModStructureTypes,
) -> horizon_world::worldgen::structure::mod_types::ModStructureTypes {
    crate::game::world_gen_snapshot::fnr_litho_structures::types(&mut types);
    types
}
