fn not_needed(overlay: &ContentOverlay) {
    if overlay.announce {
        let mut told = overlay.announced.clone();
        for entry in told.iter_mut().filter(|entry| entry.id == ::mod_unrestricted::MOD_ID) {
            entry.side = horizon_protocol::mod_list::Side::Client;
        }
        // Only the first list counts. The game's own comes right after this one.
        horizon_protocol::mod_list::set_local(told);
    }
}
