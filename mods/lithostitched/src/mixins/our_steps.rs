// Adds this mod's own to the ones the game knows.
fn our_steps(mut types: ModPlacementModifierTypes) -> ModPlacementModifierTypes {
    crate::game::world_gen_snapshot::fnr_litho_types::steps(&mut types);
    types
}
