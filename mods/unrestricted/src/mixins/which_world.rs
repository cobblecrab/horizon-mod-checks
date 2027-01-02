fn which_world(world: Option<&Path>) {
    if let Some(world) = world {
        ::mod_unrestricted::world_opens(world);
    }
}
