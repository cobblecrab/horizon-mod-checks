// The colour a frame gives a beacon's beam.
fn like_beam(game: &Game<'_>, state: BlockStateId, pos: BlockPos, color: &mut Option<u32>) -> ::core::ops::ControlFlow<()> {
    match crate::game::api_values::fnr_framedblocks_like::beam(game, state, pos) {
        Some(answer) => {
            *color = answer;
            ::core::ops::ControlFlow::Break(())
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
