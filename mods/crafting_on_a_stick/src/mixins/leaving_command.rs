// A region sends its player to another dimension a tick later, and closes their menu then without a reason. This closes a
// stick just before that.
fn leaving_command(game: &Game<'_>, target: Target, to: super::Dim) {
    if game.regions.link.is_none() || to == game.dim {
        return;
    }
    let Some(player) = game.guest_uuid_of(target) else {
        return;
    };
    game.regions.tasks.entity(
        player,
        move |region| {
            let conn = region
                .lan
                .as_ref()
                .and_then(|host| host.hub.guests.iter().find(|guest| guest.uuid == player && guest.placed))
                .map(|guest| guest.conn);
            if let Some(conn) = conn
                && region.dim != to
                && ::mod_crafting_on_a_stick::leaves(player)
            {
                region.guest_close_menus_and_tell(conn);
            }
        },
        None,
        game.regions.abandoned.as_deref(),
    );
}
