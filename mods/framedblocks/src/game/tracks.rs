// What a cart takes a framed rail for: `crate::game::cart_rails::fnr_framedblocks_tracks`. The game knows the rail that drives carts and
// the one that works them by their names only, while in Java every `PoweredRailBlock` does.
use super::*;

/// The framed rail there, under the name of the one it's like. `None`: any other block, for the game itself.
pub(in crate::game) fn like(game: &Game<'_>, cart: Option<u32>, at: BlockPos) -> Option<Rail> {
    let state = game.world.block(at.x, at.y, at.z);
    let name = ::mod_framedblocks::rails::like(state.try_into_api().ok()?)?;
    let own = game.pack.assets.registry.state(state)?;
    let shape = own.properties.get("shape").map_or("", String::as_str);
    let powered = own.properties.get("powered").is_some_and(|v| v == "true");
    Some(Rail { name: name.into(), shape: game.cart_rail_direction(cart, state, at, shape), powered })
}
