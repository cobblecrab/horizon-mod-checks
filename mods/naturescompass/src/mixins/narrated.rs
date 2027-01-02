fn narrated(game: &Game<'_>) {
    if game.native_mod_screen.as_deref() == Some(::mod_naturescompass::ID) {
        ::mod_naturescompass::spoken::keyboard_used_last(game.narration.input_type().is_keyboard());
        horizon_client::widgets::begin_screen(|| {
            horizon_client::widgets::ScreenInfo::new(::mod_naturescompass::ID, "")
        });
    }
}
