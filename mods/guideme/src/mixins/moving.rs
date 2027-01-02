// `Minecraft.runTick` moves the pictures of water, fire and so on also while the game is paused, not while `/tick freeze` is
// on. Only our own screen is touched, see `pausing.rs`.
fn moving(game: &mut Game<'_>) {
    let ours = game.screen == Screen::Mod && game.native_mod_screen.as_deref() == Some(::mod_guideme::ID);
    // Without a world nobody asks for the patterns on armour, see `trims.rs`.
    if ours && game.title.is_some() && !::mod_guideme::engine::worn().is_empty() {
        game.prepare_trims();
    }
    if ours && game.pause && !game.clock.still() && game.clock.runs_normally() {
        game.texture_ticks += 1;
    }
}
