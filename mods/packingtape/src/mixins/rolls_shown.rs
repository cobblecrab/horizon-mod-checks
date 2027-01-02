fn rolls_shown(game: &mut Game<'_>) -> ::core::ops::ControlFlow<()> {
    if crate::game::stations::packingtape_rolls::shown(game) {
        ::core::ops::ControlFlow::Break(())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
