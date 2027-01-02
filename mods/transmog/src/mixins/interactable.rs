fn interactable(game: &Game<'_>, pos: [i32; 3]) -> ::core::ops::ControlFlow<bool> {
    let [x, y, z] = pos;
    if &*game.res.facts().get(game.world.block(x, y, z)).name == ::mod_transmog::TABLE {
        return ::core::ops::ControlFlow::Break(true);
    }
    ::core::ops::ControlFlow::Continue(())
}
