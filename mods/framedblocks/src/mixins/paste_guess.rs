// The same in the game of a player who is on someone else's world: it shows the block at once.
fn paste_guess(game: &mut Game<'_>, hand: Hand) -> ::core::ops::ControlFlow<bool> {
    use ::core::ops::ControlFlow::{Break, Continue};
    use ::mod_framedblocks::blueprint::{self, Paste};
    use horizon_gameplay::api_values::TryIntoEngine;
    let player = {
        let host: &dyn mod_api::ClientHost = &*game;
        host.local_player()
    };
    let Paste::Places(block) = blueprint::paste(&*game, player, hand, false) else { return Continue(()) };
    let Ok(block) = block.try_into_engine(game.items()) else {
        blueprint::guessed();
        return Continue(());
    };
    let was = game.with_hand(hand, |game| game.held_mut().replace(block));
    let answer = game.remote_use_item_on(hand);
    game.with_hand(hand, |game| *game.held_mut() = was);
    blueprint::guessed();
    Break(answer)
}
