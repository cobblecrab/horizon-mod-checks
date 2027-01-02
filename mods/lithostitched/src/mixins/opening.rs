// The settings of a world that is being opened. A new one's aren't in its folder yet. `level` is there when the world
// was open already and another of its levels opens.
fn opening(
    root: &::std::path::Path,
    settings: ::core::option::Option<&::horizon_core::nbt::Tag>,
    level: ::core::option::Option<&SaveDir>,
) {
    if level.is_none() {
        crate::game::world_gen_snapshot::fnr_litho_waiting::open(root);
    }
    crate::game::world_gen_snapshot::fnr_litho_engine::opening(root, settings);
}
