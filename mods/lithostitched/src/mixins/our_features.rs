// Adds this mod's own to the ones the game knows.
fn our_features(mut types: ModFeatureTypes) -> ModFeatureTypes {
    crate::game::world_gen_snapshot::fnr_litho_types::features(&mut types);
    types
}
