// The function itself, also with what other mods change in it, and this mod's files of the chosen data packs beside that.
fn new_world_files(
    folder: ::core::option::Option<&::std::path::Path>,
    resources: &::std::path::Path,
    chosen: &[::std::string::String],
    biomes: &::horizon_client::biome::Biomes,
    additional: &[::std::sync::Arc<::horizon_client::datapack::DataPack>],
) -> ::core::ops::ControlFlow<horizon_world::worldgen::overrides::WorldgenOverrides> {
    let ::core::option::Option::Some(mut overrides) = crate::game::world_gen_snapshot::fnr_litho_engine::with_others(|| {
        crate::game::world_loading::creation_worldgen_overrides(folder, resources, chosen, biomes, additional)
    }) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let empty = ::std::path::PathBuf::new();
    let packs = super::pack_finders::data_repository(folder.unwrap_or(&empty), resources, additional);
    let enabled: ::std::vec::Vec<_> =
        chosen.iter().filter_map(|id| packs.iter().find(|pack| &pack.id == id)).collect();
    let enabled: ::std::vec::Vec<&::horizon_client::datapack::DataPack> = enabled.iter().map(|pack| &**pack).collect();
    crate::game::world_gen_snapshot::fnr_litho_engine::add_packs(&mut overrides, &enabled, ::core::option::Option::None);
    ::core::ops::ControlFlow::Break(overrides)
}
