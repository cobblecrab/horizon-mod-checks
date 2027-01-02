fn linked(game: &Game<'_>, url: &str, size: (f32, f32)) -> ::core::ops::ControlFlow<horizon_client::confirm_screen::Choice> {
    if !::mod_guideme::spoken::is_ours(url) {
        return ::core::ops::ControlFlow::Continue(());
    }
    ::core::ops::ControlFlow::Break(horizon_client::confirm_screen::Choice::new(
        &game.gui.atlas.font,
        size,
        &Text::translate("chat.link.confirmTrusted", &[]),
        &Text::literal(url),
        3,
        100.0,
    ))
}
