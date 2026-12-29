// Closes the sticks of the players who are about to be sent to another dimension, where they still stand.
fn leaving_level(game: &mut Game<'_>) {
    let going: Vec<(u32, Dim)> = game.level_teleports.iter().map(|teleport| (teleport.conn, teleport.dim)).collect();
    for (conn, to) in going {
        let Some(host) = game.lan.as_ref() else {
            return;
        };
        let Some(guest) = host.hub.guest(conn) else {
            // A region has them. It sends them away itself, and closes their stick just before that.
            let elsewhere = host.hub.lan.shared.roster_others(|other| host.hub.guest(other).is_some());
            if let Some(player) = elsewhere.into_iter().find(|other| other.conn == conn).map(|other| other.uuid) {
                game.regions.tasks.entity(
                    player,
                    move |region| {
                        let here = region.lan.as_ref().and_then(|host| host.hub.guest(conn)).is_some();
                        if here && region.dim != to && ::mod_crafting_on_a_stick::leaves(player) {
                            region.guest_close_menus_and_tell(conn);
                        }
                    },
                    None,
                    game.regions.abandoned.as_deref(),
                );
            }
            continue;
        };
        let from = Dim::from_name(guest.dimension);
        if from == to || !::mod_crafting_on_a_stick::leaves(guest.uuid) {
            continue;
        }
        // Somebody whose pearl lands in another dimension isn't in the one that is in place now.
        let place = game.dim;
        if from != place && game.enter_level(from).is_err() {
            continue;
        }
        game.guest_close_menus_and_tell(conn);
        if from != place {
            let _ = game.enter_level(place);
        }
    }
}
