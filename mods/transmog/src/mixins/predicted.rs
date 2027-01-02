fn predicted(game: &mut Game<'_>, window: i32) {
    if let Some(fuel) = ::mod_transmog::open::predicted() {
        ::mod_transmog::open::predict(None);
        crate::game::native_hooks::fnr_transmog_screen::set_fuel(game, window, fuel);
    }
}
