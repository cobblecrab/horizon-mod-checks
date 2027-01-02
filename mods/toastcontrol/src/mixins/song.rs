// On the pause screen the song is part of the screen.
fn song(game: &mut Game<'_>, hidden: bool) -> ::core::ops::ControlFlow<()> {
    if game.screen == super::Screen::Paused || ::mod_toastcontrol::song::later(hidden) {
        ::core::ops::ControlFlow::Continue(())
    } else {
        ::core::ops::ControlFlow::Break(())
    }
}
