// Two framed chests as one window, and the window of a framed hopper, which is called otherwise than its block: `crate::game::lan_actions::menus::fnr_framedblocks_chest_menu`. The game calls every double chest "Large
// Chest" and a mod can't say otherwise, so one without a name of its own is opened here, as `open_block_menu_with_opener` does it.
use ::mod_framedblocks::chest;
use ::mod_framedblocks::insides::{self, Inside};

use super::*;
use crate::game::api_values::TryIntoApi;

pub(super) fn open(game: &mut Game<'_>, conn: u32, pos: (i32, i32, i32), spectator: bool) -> ::core::ops::ControlFlow<MenuOpen> {
    use ::core::ops::ControlFlow::{Break, Continue};
    let Ok(state) = game.world.block(pos.0, pos.1, pos.2).try_into_api() else { return Continue(()) };
    let (title, menu, slots, other) = if insides::is_a(state, Inside::Hopper) {
        // `HopperBlock.useWithoutItem`
        if !spectator {
            crate::game::storage::fnr_framedblocks_chest::count(game, conn, "minecraft:inspect_hopper");
        }
        ("title.framedblocks.framed_hopper", "minecraft:hopper", Slots::Block(pos), pos)
    } else {
        let Some(title) = chest::title(state) else { return Continue(()) };
        let Some((other, right)) = game.chest_partner(pos) else { return Continue(()) };
        (title, "minecraft:generic_9x6", if right { Slots::Double(pos, other) } else { Slots::Double(other, pos) }, other)
    };
    if [pos, other].into_iter().any(|half| game.block_name_plain(half).is_some() || game.world.block_lock(half).is_some()) {
        return Continue(());
    }
    // Horizon keeps no slots for a block that nothing was put in yet, and grows them as its own window opens. Without them the other half's
    // things, or the player's, would stand in their place.
    for half in [pos, other] {
        game.open_mod_menu(half);
    }
    let generation = game.world.block_entities.generation(&pos);
    let Some(guest) = game.lan.as_ref().and_then(|host| host.hub.guest(conn)) else { return Break(MenuOpen::Refused) };
    let (uuid, name) = (guest.uuid, guest.name.clone());
    if !game.guest_may_open(conn, menu, Some([pos.0, pos.1, pos.2]), false) {
        return Break(MenuOpen::Cancelled);
    }
    let mut cancel = false;
    game.native_inventory_block_start(uuid, &name, [pos.0, pos.1, pos.2], &mut cancel);
    if cancel {
        return Break(MenuOpen::Refused);
    }
    game.guest_close_all(conn);
    let items = game.lan.as_ref().and_then(|host| slots.read(&game.world, host.hub.guest(conn)?));
    let (Some(items), Some(host)) = (items, game.lan.as_mut()) else { return Break(MenuOpen::Refused) };
    let title = ::horizon_protocol::text::translatable(title, &[]);
    if host.hub.open_container(conn, menu, None, title, pos, slots, items, None).is_none() {
        return Break(MenuOpen::Refused);
    }
    host.hub.set_menu_block_entity_generation(conn, generation);
    if !spectator {
        if let Some(instance) = host.hub.guest(conn).map(|guest| guest.menu_generation) {
            host.menus.entry(conn).or_default().opener = Some((instance, generation));
        }
        game.container_openers_changed(pos, true);
    }
    game.player_menu_opening(conn);
    Break(MenuOpen::Opened)
}
