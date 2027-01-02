fn names(game: &mut Game<'_>, camera: glam::DVec3, out: &mut Vec<Vertex>, see_through: &mut Vec<Vertex>) {
    crate::game::names::fnr_framedblocks_names::draw(game, camera, out, see_through);
}
