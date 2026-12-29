// The windows of blocks that work on items while the player looks, such as an anvil: they are private to the file that has
// them, so this is a part of that file: `crate::game::lan_stations::fnr_jei_stations`.
use ::mod_jei::transfer::fill::Request;

use super::{Answer, Game};

/// Moves a recipe into the open one. None: it isn't open any more.
pub fn fill(game: &mut Game, conn: u32, window: i32, request: &Request) -> Option<bool> {
    let mut moved = false;
    let open = game.lan_station_op(conn, Some(window), Answer::Whole, |menu, env| {
        moved = crate::game::lan_crafting::fnr_jei_fill::run(menu, env, request);
    });
    open.then_some(moved)
}
