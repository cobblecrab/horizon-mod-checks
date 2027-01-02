fn leaving(game: &mut Game<'_>, conn: u32, removal: MenuRemoval) {
    let gone = matches!(removal, MenuRemoval::Disconnected);
    if gone || ::mod_transmog::stopping() {
        crate::game::lan_crafting::fnr_transmog_menu::closed(game, conn, gone);
    }
}
