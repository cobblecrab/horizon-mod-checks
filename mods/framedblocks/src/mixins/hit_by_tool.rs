// A tool does something to the block that is hit: no crack, and the next hit only after a while, as after a broken block.
fn hit_by_tool(game: &mut Game<'_>, start: bool) -> ::core::ops::ControlFlow<bool> {
    use ::core::ops::ControlFlow::{Break, Continue};
    let waits = game.remote.as_ref().is_none_or(|remote| !start && remote.destroy_delay > 0);
    if waits || game.spectator() {
        return Continue(());
    }
    let Some(hit) = game.pick() else { return Continue(()) };
    let within = game.border.contains(f64::from(hit.pos[0]), f64::from(hit.pos[2]));
    if !within || game.remote_break_restricted(hit.pos) {
        return Continue(());
    }
    let ours = {
        let host: &dyn mod_api::ClientHost = &*game;
        host.local_player().is_some_and(|player| ::mod_framedblocks::left_click_does(host, player, hit.pos))
    };
    if !ours {
        return Continue(());
    }
    game.stop_remote_mining();
    game.mining = None;
    let sequence = game.next_sequence();
    game.send(S::PlayerAction(play::PlayerAction { action: 0, pos: hit.pos, direction: face_direction(hit.face), sequence }));
    if let Some(remote) = game.remote.as_mut() {
        remote.destroy_delay = 5;
    }
    Break(true)
}
