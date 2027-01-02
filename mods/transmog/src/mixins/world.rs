fn world(
    game: &mut Game<'_>,
    camera: glam::DVec3,
    alpha: f64,
    view: Option<&horizon_client::gfx::JoinedFrusta>,
    out: &mut Vec<Vertex>,
    additive: &mut Vec<Vertex>,
) -> ::core::ops::ControlFlow<()> {
    crate::game::native_hooks::fnr_transmog_looks::world(game, |game| game.joined_geometry(camera, alpha, view, out, additive))
}
