fn window(game: &Game<'_>, menu: &str, data: &[i32], batch: &mut HudBatch, origin: [f32; 2]) {
    crate::game::native_hooks::fnr_transmog_screen::draw(game, menu, data, batch, origin);
}
