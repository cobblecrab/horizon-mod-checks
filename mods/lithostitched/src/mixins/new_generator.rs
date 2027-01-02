// A dimension's generator is ready. It gets the structures that this mod lays out the way it gets saved ones.
fn new_generator(terrain: &VanillaTerrain, dimension: Dim, save: &Arc<SaveDir>) {
    crate::game::world_gen_snapshot::fnr_litho_structures::made(terrain, dimension.id(), save);
}
