fn still_valid(game: &Game<'_>, guest: &horizon_client::lan::guest::Guest) -> ::core::ops::ControlFlow<bool> {
    match crate::game::lan_crafting::fnr_transmog_menu::still_valid(game, guest) {
        Some(valid) => ::core::ops::ControlFlow::Break(valid),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
