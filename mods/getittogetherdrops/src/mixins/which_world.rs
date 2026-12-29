fn which_world(world: Option<&Path>) {
    if let Some(world) = world {
        ::mod_getittogetherdrops::world_opens(world);
    }
}
