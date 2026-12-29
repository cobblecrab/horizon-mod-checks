// The pearl of a region's player landed in another dimension, which takes them there.
fn leaving_pearl(game: &mut Game<'_>, player: u128, to: Dim) {
    let conn = game
        .lan
        .as_ref()
        .and_then(|host| host.hub.guests.iter().find(|guest| guest.uuid == player && guest.placed))
        .filter(|guest| !guest.dead && guest.bed.is_none())
        .map(|guest| guest.conn);
    if let Some(conn) = conn
        && game.dim != to
        && ::mod_crafting_on_a_stick::leaves(player)
    {
        game.guest_close_menus_and_tell(conn);
    }
}
