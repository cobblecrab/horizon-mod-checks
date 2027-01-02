fn hit(game: &Game<'_>, id: i32, distance: f64) {
    if game.held_range_allows(distance) {
        crate::game::native_hooks::fnr_transmog_looks::fight(game, id);
    }
}
