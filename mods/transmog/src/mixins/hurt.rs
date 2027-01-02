fn hurt(game: &Game<'_>, packet: &DamageEvent) {
    if let Some(by) = packet.cause.filter(|_| packet.id == game.own_entity_id()) {
        crate::game::native_hooks::fnr_transmog_looks::fight(game, by);
    }
}
