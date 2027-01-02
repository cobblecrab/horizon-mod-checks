fn wings(
    game: &Game<'_>,
    mob: &Mob,
    worn: Option<&str>,
    camera: glam::DVec3,
    partial: f32,
    light: u32,
    out: &mut Vec<horizon_client_render::render_geometry::Vertex>,
) -> ::core::ops::ControlFlow<()> {
    crate::game::native_hooks::fnr_transmog_looks::own_chest(game, mob, worn, |look| {
        game.player_elytra_geometry(mob, look, camera, partial, light, out);
    })
}
