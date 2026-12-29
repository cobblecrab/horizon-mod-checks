// Takes everything out of an open stick and drops it: first what is on the pointer, then the inputs.
fn dropping(game: &mut Game<'_>, conn: u32, removal: MenuRemoval) {
    let Some(host) = game.lan.as_mut() else {
        return;
    };
    let Some(guest) = host.hub.guests.iter().position(|guest| guest.conn == conn) else {
        return;
    };
    let gone = matches!(removal, MenuRemoval::Disconnected);
    if !::mod_crafting_on_a_stick::drops(host.hub.guests[guest].uuid, gone) {
        return;
    }
    let Some(menus) = host.menus.get_mut(&conn) else {
        return;
    };
    menus.portable = None;
    let mut inputs: Vec<_> = if let Some((_, _, table, _)) = menus.crafting.table.take() {
        (1..10).map(|slot| table.slot(slot).cloned()).collect()
    } else if let Some(station) = menus.station.take() {
        crate::game::lan_stations::station_inputs(&station)
    } else {
        return;
    };
    game.guest_drop_carried(guest);
    game.retain_held_menu_inputs(guest, &mut inputs);
    game.drop_guest_items(guest, inputs.into_iter().flatten().collect());
}
