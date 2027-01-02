// Horizon asks only the server what a mod's block does when it is used, so the hand would not swing right away.
fn using(game: &Game<'_>, hand: Hand, hit: &super::super::Hit) -> ::core::ops::ControlFlow<(InteractionResult, DryUse)> {
    let [x, y, z] = hit.pos;
    if hand == Hand::Main && &*game.res.facts().get(game.world.block(x, y, z)).name == ::mod_transmog::TABLE {
        return ::core::ops::ControlFlow::Break((InteractionResult::Success, DryUse::default()));
    }
    ::core::ops::ControlFlow::Continue(())
}
