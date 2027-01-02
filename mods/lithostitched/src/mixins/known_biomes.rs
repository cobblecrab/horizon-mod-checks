// The game's own list of biomes, with this mod's changes to them.
fn known_biomes(
    resources: &std::path::Path,
    base: &Arc<horizon_client::biome::Biomes>,
    enabled: &[&horizon_client::datapack::DataPack],
) -> ::core::ops::ControlFlow<Arc<horizon_client::biome::Biomes>> {
    match crate::game::world_gen_snapshot::fnr_litho_engine::known_biomes(resources, base, enabled) {
        ::core::option::Option::Some(biomes) => ::core::ops::ControlFlow::Break(biomes),
        ::core::option::Option::None => ::core::ops::ControlFlow::Continue(()),
    }
}
