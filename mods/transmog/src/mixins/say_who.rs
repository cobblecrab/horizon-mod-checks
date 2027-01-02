// `ServerLevel.broadcastDamageEvent` with who did it, when that was a player.
fn say_who(
    game: &Game<'_>,
    conn: u32,
    source: ::horizon_world::damage_source::DamageTypeId,
) -> ::core::ops::ControlFlow<()> {
    if crate::game::native_hooks::fnr_transmog_looks::say_who(game, conn, source) {
        return ::core::ops::ControlFlow::Break(());
    }
    ::core::ops::ControlFlow::Continue(())
}
