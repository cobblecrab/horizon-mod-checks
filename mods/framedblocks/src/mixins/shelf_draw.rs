fn shelf_draw(game: &Game<'_>, camera: glam::DVec3, out: &mut Vec<Vertex>) {
    fnr_framedblocks_shelf::draw(game, camera, out);
}
