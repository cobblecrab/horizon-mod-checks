// `/tp` of a player in another region to somebody in another dimension. The same as Horizon does, but their stick closes
// first. Without an open stick Horizon does it all itself.
fn leaving_to_player(game: &mut Game<'_>, ctx: &Context) -> ::core::ops::ControlFlow<R<i32>> {
    let Some(Arg::Entity(selector)) = ctx.get("targets") else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Some((uuid, name)) = game.remote_player_of(selector) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    if !::mod_crafting_on_a_stick::has_open(uuid) {
        return ::core::ops::ControlFlow::Continue(());
    }
    let (position, dim, rotation, destination) = match game.teleport_destination(ctx) {
        Ok(found) => found,
        Err(error) => return ::core::ops::ControlFlow::Break(Err(error)),
    };
    game.regions.tasks.entity(
        uuid,
        move |region| {
            let conn = region
                .lan
                .as_ref()
                .and_then(|host| host.hub.guests.iter().find(|guest| guest.uuid == uuid && guest.placed))
                .map(|guest| guest.conn);
            if let Some(conn) = conn
                && region.dim != dim
                && ::mod_crafting_on_a_stick::leaves(uuid)
            {
                region.guest_close_menus_and_tell(conn);
            }
            region.teleport_player_task(
                uuid,
                super::region_tasks::Arrival {
                    dim,
                    position,
                    rotation,
                    keep_motion: false,
                },
            );
        },
        None,
        game.regions.abandoned.as_deref(),
    );
    game.feedback(Text::translate(
        "commands.teleport.success.entity.single",
        &[Text::literal(name), destination],
    ));
    ::core::ops::ControlFlow::Break(Ok(1))
}
