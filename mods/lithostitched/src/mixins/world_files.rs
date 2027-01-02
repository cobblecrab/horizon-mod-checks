// The function itself, also with what other mods change in it, and this mod's files of the world's data packs beside that.
fn world_files(
    root: &::std::path::Path,
    resources: &::std::path::Path,
    biomes: &::horizon_client::biome::Biomes,
    features: &[::std::string::String],
    saved: ::core::option::Option<&::horizon_client::datapack::Selection>,
    additional: &[::std::sync::Arc<::horizon_client::datapack::DataPack>],
) -> ::core::ops::ControlFlow<(horizon_world::worldgen::overrides::WorldgenOverrides, Vec<String>)> {
    let ::core::option::Option::Some((mut overrides, warnings)) =
        crate::game::world_gen_snapshot::fnr_litho_engine::with_others(|| {
            crate::game::world_gen_snapshot::worldgen_overrides_with_selection(root, resources, biomes, features, saved, additional)
        })
    else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let packs = super::pack_finders::data_repository(root, resources, additional);
    let enabled = ::horizon_client::datapack::enabled_ids(saved, &packs, features);
    let enabled: ::std::vec::Vec<_> =
        enabled.iter().filter_map(|id| packs.iter().find(|pack| &pack.id == id)).collect();
    let enabled: ::std::vec::Vec<&::horizon_client::datapack::DataPack> = enabled.iter().map(|pack| &**pack).collect();
    crate::game::world_gen_snapshot::fnr_litho_engine::add_packs(&mut overrides, &enabled, ::core::option::Option::Some(root));
    ::core::ops::ControlFlow::Break((overrides, warnings))
}
