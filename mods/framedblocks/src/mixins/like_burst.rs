// A frame that breaks: crumbs of each half.
fn like_burst(game: &mut Game<'_>, pos: [i32; 3], state: BlockStateId) -> ::core::ops::ControlFlow<()> {
    if crate::game::api_values::fnr_framedblocks_like::burst(game, pos, state) {
        return ::core::ops::ControlFlow::Break(());
    }
    ::core::ops::ControlFlow::Continue(())
}
