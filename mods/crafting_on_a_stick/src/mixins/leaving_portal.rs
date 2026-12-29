// The same through a portal. After the End's credits a new player begins, and that one isn't sent anywhere.
fn leaving_portal(game: &mut Game<'_>, conn: u32, to: Dim, credits: bool) {
    if credits || to == game.dim {
        return;
    }
    let Some(player) = game.lan.as_ref().and_then(|host| host.hub.guest(conn)).map(|guest| guest.uuid) else {
        return;
    };
    if ::mod_crafting_on_a_stick::leaves(player) {
        game.guest_close_menus_and_tell(conn);
    }
}
