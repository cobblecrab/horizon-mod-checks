fn pausing(game: &Game<'_>) -> ::core::ops::ControlFlow<bool> {
    let ours = game.screen == Screen::Mod && game.native_mod_screen.as_deref() == Some(::mod_guideme::ID);
    let pauses = ours
        && game.has_singleplayer_server()
        && !game.is_published()
        && !game.has_split_players()
        && game.title.is_none()
        && !game.dialog_open()
        && game.book.is_none();
    match pauses {
        true => ::core::ops::ControlFlow::Break(true),
        false => ::core::ops::ControlFlow::Continue(()),
    }
}
