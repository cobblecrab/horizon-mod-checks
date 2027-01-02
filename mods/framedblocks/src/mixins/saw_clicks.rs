// A click that makes something in a framing saw, or that moves things with shift there.
fn saw_clicks(game: &mut Game<'_>, conn: u32, click: &play::ContainerClick) -> ::core::ops::ControlFlow<bool> {
    if crate::game::lan_crafting::fnr_framedblocks_applicator::clicked(game, conn, click) {
        ::core::ops::ControlFlow::Break(true)
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
