fn chest_opened(game: &mut Game<'_>, key: (i32, i32, i32), open: bool) -> ::core::ops::ControlFlow<bool> {
    if crate::game::storage::fnr_framedblocks_chest::opened(game, key, open) {
        return ::core::ops::ControlFlow::Break(false);
    }
    ::core::ops::ControlFlow::Continue(())
}
