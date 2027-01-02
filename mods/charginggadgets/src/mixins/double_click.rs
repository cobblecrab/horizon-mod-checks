fn double_click(game: &mut Game<'_>, conn: u32, click: &play::ContainerClick) -> ::core::ops::ControlFlow<bool> {
    const DOUBLE: i32 = 6;
    if click.input != DOUBLE {
        return ::core::ops::ControlFlow::Continue(());
    }
    let ours = game.lan.as_ref().and_then(|host| host.hub.guest(conn)).filter(|guest| !guest.spectator() && !guest.dead).and_then(|guest| {
        let menu = guest.menu.as_ref().filter(|menu| menu.window == click.container)?;
        let horizon_client::lan::menu::Slots::Block(pos) = menu.slots else { return None };
        // On a slot with something in it that is no double-click.
        let empty = menu.sent.get(usize::try_from(click.slot).ok()?)?.is_none();
        (*menu.registry_id == *::mod_charginggadgets::MENU && empty).then(|| Some((pos, guest.carried.clone()?)))?
    });
    let Some(((x, y, z), held)) = ours else { return ::core::ops::ControlFlow::Continue(()) };
    let Ok(held) = crate::game::api_values::TryIntoApi::try_into_api(&held) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let mut more = 0;
    game.as_guest_here(conn, |game| more = ::mod_charginggadgets::gather(game, [x, y, z], &held, click.button != 0));
    if let Some(host) = game.lan.as_mut() {
        host.hub.update_guest(conn, |guest| {
            if let Some(held) = guest.carried.as_mut() {
                held.count += more;
            }
        });
        host.hub.resend_menu(conn, click.container, &game.world);
    }
    ::core::ops::ControlFlow::Break(true)
}
