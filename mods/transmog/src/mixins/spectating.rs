// A spectator can look into a table too. Horizon lets them do so only at blocks whose slots it keeps itself.
fn spectating(game: &mut Game<'_>, pos: [i32; 3]) -> ::core::ops::ControlFlow<()> {
    let [x, y, z] = pos;
    let state = game.world.block(x, y, z);
    if &*game.res.facts().get(state).name != ::mod_transmog::TABLE {
        return ::core::ops::ControlFlow::Continue(());
    }
    if let Some(hit) = game.pick() {
        let click = game.block_click(&hit, mod_api::Hand::Main, None);
        game.native_use_without_item(state, &click, &mut None);
    }
    ::core::ops::ControlFlow::Break(())
}
