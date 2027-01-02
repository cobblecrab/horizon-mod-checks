fn pausing(game: &Game<'_>) -> ::core::ops::ControlFlow<bool> {
    // The game asks this at the end of every frame.
    super::levels::explorerscompass::creative_inventory(game);
    let ours = game.screen == Screen::Mod && game.native_mod_screen.as_deref() == Some(::mod_explorerscompass::ID);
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
