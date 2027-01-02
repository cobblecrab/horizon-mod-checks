fn ghost_asks(game: &mut Game<'_>, title: bool, camera: [f64; 3], entities: &mut Vec<Vertex>) {
    if !title {
        crate::game::remote::fnr_framedblocks_ghost::look(game);
        crate::game::maps::fnr_framedblocks_maps::draw(game, camera, entities);
    }
}
