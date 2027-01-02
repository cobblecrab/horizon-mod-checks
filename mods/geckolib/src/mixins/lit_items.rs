fn lit_items(
    game: &Game<'_>,
    state: &ItemRenderState,
    tier: u8,
    hdr_light: u8,
    pose: ::glam::Mat4,
    light: u32,
    lights: (::glam::Vec3, ::glam::Vec3),
    out: &mut Vec<Vertex>,
) -> ::core::ops::ControlFlow<()> {
    let as_usual = |part: &ItemRenderState, out: &mut Vec<Vertex>| crate::game::item_draw::fnr_geckolib_items::usual(|| game.submit_item_lit_hdr(part, (tier, hdr_light), pose, light, lights, out));
    match crate::game::item_draw::fnr_geckolib_items::submit(game, state, pose, out, as_usual) {
        Some(()) => ::core::ops::ControlFlow::Break(()),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
