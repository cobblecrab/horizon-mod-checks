fn narrated(game: &Game<'_>) {
    if game.native_mod_screen.as_deref() == Some(::mod_explorerscompass::ID) {
        horizon_client::widgets::begin_screen(|| {
            horizon_client::widgets::ScreenInfo::new(::mod_explorerscompass::ID, "")
        });
    }
}
