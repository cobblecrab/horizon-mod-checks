// The game ticks all creatures with one world. Ours gives each the rules of its own place.
fn hour_creatures(
    game: &mut Game<'_>,
) -> ::core::ops::ControlFlow<Result<()>> {
    if !::mod_lithostitched::atmosphere::any_hours() {
        return ::core::ops::ControlFlow::Continue(());
    }
    ::core::ops::ControlFlow::Break(crate::game::creatures::fnr_litho_creatures::tick_creatures(game))
}
