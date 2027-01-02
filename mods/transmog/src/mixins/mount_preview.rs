fn mount_preview(game: &Game<'_>, mob: Mob) -> Mob {
    crate::game::native_hooks::fnr_transmog_looks::dressed(game, mob)
}
