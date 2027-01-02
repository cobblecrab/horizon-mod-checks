fn chest_shut(game: &mut Game<'_>, conn: u32, pos: (i32, i32, i32), spectator: bool) -> ::core::ops::ControlFlow<MenuOpen> {
    if crate::game::storage::fnr_framedblocks_chest::stays_shut(game, conn, pos, spectator) {
        return ::core::ops::ControlFlow::Break(MenuOpen::Cancelled);
    }
    fnr_framedblocks_chest_menu::open(game, conn, pos, spectator)
}
