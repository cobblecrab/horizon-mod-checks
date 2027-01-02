fn chest_quiet(game: &mut Game<'_>, pos: (i32, i32, i32)) -> ::core::ops::ControlFlow<()> {
    if crate::game::storage::fnr_framedblocks_chest::silent(game, pos) {
        return ::core::ops::ControlFlow::Break(());
    }
    ::core::ops::ControlFlow::Continue(())
}
