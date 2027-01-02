fn over_own(game: &Game<'_>) -> ::core::ops::ControlFlow<Option<(i32, u64)>> {
    let ours = ::mod_guideme::client::hotkey::over_inventory()
        && (game.screen == Screen::Inventory || game.native_mod_screen.as_deref() == Some(::mod_guideme::ID))
        && game.remote.as_ref().is_none_or(|remote| remote.menu.as_ref().is_none());
    match ours {
        true => ::core::ops::ControlFlow::Break(Some((0, 0))),
        false => ::core::ops::ControlFlow::Continue(()),
    }
}
