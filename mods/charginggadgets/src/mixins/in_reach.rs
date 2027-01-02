fn in_reach(game: &Game<'_>, guest: &horizon_client::lan::guest::Guest) -> ::core::ops::ControlFlow<bool> {
    let Some(menu) = guest.menu.as_ref().filter(|menu| *menu.registry_id == *::mod_charginggadgets::MENU) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Slots::Block((x, y, z)) = menu.slots else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let near = ::mod_charginggadgets::in_reach([x, y, z], guest.position);
    ::core::ops::ControlFlow::Break(menu.slots.valid(&game.world) && near)
}
