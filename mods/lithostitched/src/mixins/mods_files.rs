// The files of all mods, before anything makes land.
fn mods_files(resources: &::horizon_assets::resource_source::ResourceRoot) {
    crate::game::world_gen_snapshot::fnr_litho_engine::begin(resources.data_changes());
}
