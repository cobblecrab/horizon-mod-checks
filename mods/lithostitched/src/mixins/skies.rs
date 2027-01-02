// The files of the world that opens, which the game reads for the shapes of its levels first.
fn skies(
    root: &::std::path::Path,
    resources: &::std::path::Path,
    biomes: &::horizon_client::biome::Biomes,
    features: &[::std::string::String],
    additional: &[::std::sync::Arc<::horizon_client::datapack::DataPack>],
) {
    crate::game::world_gen_snapshot::fnr_litho_engine::skies(resources, || worldgen_overrides_of(root, resources, biomes, features, additional).0);
}
