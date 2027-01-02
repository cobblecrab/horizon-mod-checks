// Adds this mod's own to the ones the game knows.
fn our_biomes(mut types: ModBiomeMapperTypes) -> ModBiomeMapperTypes {
    crate::game::world_gen_snapshot::fnr_litho_types::biomes(&mut types);
    types
}
