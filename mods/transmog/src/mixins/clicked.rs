fn clicked(game: &mut Game<'_>, conn: u32, click: &play::ContainerClick) -> ::core::ops::ControlFlow<bool> {
    if crate::game::lan_crafting::fnr_transmog_menu::clicked(game, conn, click) {
        return ::core::ops::ControlFlow::Break(true);
    }
    ::core::ops::ControlFlow::Continue(())
}
