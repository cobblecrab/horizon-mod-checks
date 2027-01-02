fn trims(wanted: Vec<TrimTexture>, game: &Game<'_>) -> Vec<TrimTexture> {
    let mut wanted = wanted;
    if game.screen == crate::game::Screen::Mod && game.native_mod_screen.as_deref() == Some(::mod_guideme::ID) {
        let worn = ::mod_guideme::engine::worn().into_iter();
        wanted.extend(worn.map(|(texture, palette)| TrimTexture { texture, palette }));
    }
    wanted
}
