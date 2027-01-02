// A blueprint puts its block down as if the player held that block: the game does everything it does for any block.
fn paste(game: &mut Game<'_>, hit: &crate::game::Hit, hand: Hand) -> ::core::ops::ControlFlow<Option<mod_api::InteractionResult>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    use ::mod_framedblocks::blueprint::{self, Paste};
    if game.remote.is_some() {
        return Continue(());
    }
    let player = game.native_acting_player();
    match blueprint::paste(&*game, player, hand, true) {
        Paste::No => return Continue(()),
        Paste::Fails => {
            blueprint::refuse(&mut *game, player, hand);
            return Break(Some(mod_api::InteractionResult::Fail));
        }
        Paste::Places(block) => blueprint::hold(&mut *game, Some(block)),
    }
    let result = game.use_hand(Some(hit));
    blueprint::hold(&mut *game, None);
    if let Err(error) = result {
        { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[framedblocks] couldn't put down a copied block: {error:?}"); }
    }
    let placed = blueprint::pasted(&mut *game);
    if placed {
        game.award_stat("used", ::mod_framedblocks::tools::BLUEPRINT, 1);
    }
    Break(Some(if placed { mod_api::InteractionResult::Success } else { mod_api::InteractionResult::Fail }))
}
