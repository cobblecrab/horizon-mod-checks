fn rolls_in_crafter(game: &Game<'_>) -> ::core::ops::ControlFlow<Option<ItemStack>> {
    let Some(key) = game.container else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Some(crafter) = game.crafter_at(key) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    match crate::game::stations::packingtape_rolls::in_crafter(game, [key.0, key.1, key.2], &crafter.items) {
        Some(made) => ::core::ops::ControlFlow::Break(Some(made)),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
