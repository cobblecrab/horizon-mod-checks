fn hurt_by(game: &Game<'_>, kind: &str, by: u32) {
    if let Some(player) = &game.player {
        crate::game::native_hooks::fnr_transmog_looks::hurt_by(player.entity_id, kind, by as i32);
    }
}
