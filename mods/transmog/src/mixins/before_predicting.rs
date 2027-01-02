fn before_predicting(game: &mut Game<'_>) {
    let fuel = crate::game::native_hooks::fnr_transmog_screen::fuel(game);
    ::mod_transmog::open::predict(fuel.map(|(_, fuel)| fuel));
}
