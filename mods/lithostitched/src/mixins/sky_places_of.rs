// See with_places. This only looks which kind of dimension it is.
fn sky_places_of(resources: &Resources, dimension: &str) {
    crate::game::world_gen_snapshot::fnr_litho_sky::entered(resources.core.item_data.root(), dimension);
}
