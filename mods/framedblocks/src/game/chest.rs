// Framed chests beside each other are one, as the game's own: `crate::game::storage::fnr_framedblocks_chest`. Horizon joins only its own
// chests, and opens a mod's block without asking whether something is in the way of a lid.
use ::mod_framedblocks::chest;

use super::*;
use crate::game::api_values::TryIntoApi;

type Key = (i32, i32, i32);

fn state(game: &Game<'_>, (x, y, z): Key) -> Option<::mod_api::BlockState> {
    game.world.block(x, y, z).try_into_api().ok()
}

/// The other half of a framed chest, and whether this is the right one.
pub(in crate::game) fn partner(game: &Game<'_>, key: Key) -> ::core::ops::ControlFlow<Option<(Key, bool)>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    let Some(own) = state(game, key).filter(|own| chest::is_chest(*own)) else { return Continue(()) };
    let found = chest::partner([key.0, key.1, key.2], own, |[x, y, z]| state(game, (x, y, z)));
    Break(found.map(|([x, y, z], right)| ((x, y, z), right)))
}

fn opens_by_hand(game: &Game<'_>, key: Key) -> bool {
    let host: &dyn ::mod_api::Host = game;
    state(game, key).is_some_and(|state| chest::holds(state) && !chest::is_chest(state) || host.block_key(::mod_framedblocks::saw_window::POWERED) == Some(state.block()))
}

/// `Player.awardStat`. The window opens after the click, when Horizon no longer says who clicked, so the player is asked by the connection.
pub(in crate::game) fn count(game: &mut Game<'_>, conn: u32, what: &str) {
    let Some(uuid) = game.lan.as_ref().and_then(|host| host.hub.guest(conn)).map(|guest| guest.uuid) else { return };
    let known: &dyn ::mod_api::Host = &*game;
    if let Some(player) = known.player(uuid) {
        chest::counted(game, player, what);
    }
}

/// Whether a click on a framed chest opens nothing: `FramedChestBlock.useWithoutItem`.
pub(in crate::game) fn stays_shut(game: &mut Game<'_>, conn: u32, key: Key, spectator: bool) -> bool {
    // `getMenuProvider`, all that a spectator can open: only the chest has it, the secret storage and the powered saw don't.
    if spectator && opens_by_hand(game, key) {
        return true;
    }
    if !state(game, key).is_some_and(chest::is_chest) {
        return false;
    }
    if game.chest_blocked_at(key) {
        return true;
    }
    if !spectator {
        count(game, conn, "minecraft:open_chest");
    }
    game.chest_partner(key).is_some_and(|(other, _)| game.chest_blocked_at(other))
}

/// A player opened or closed the block at `key`. Whether it is one of ours: it makes its own sounds.
pub(in crate::game) fn opened(game: &mut Game<'_>, (x, y, z): Key, open: bool) -> bool {
    let ours = state(game, (x, y, z)).is_some_and(|state| chest::title(state).is_some());
    if let Some(level) = game.native_level_here().filter(|_| ours || !open) {
        chest::opened(game, level, [x, y, z], open);
    }
    ours
}

/// Whether the block at `key` is one of ours, for which the game tells nobody that it was opened.
pub(in crate::game) fn silent(game: &Game<'_>, key: Key) -> bool {
    state(game, key).is_some_and(|state| chest::title(state).is_some())
}
