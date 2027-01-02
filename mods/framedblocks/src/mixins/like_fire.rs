// How a frame burns: as what is in it.
fn like_fire(level: &GameLevel<'_>, state: BlockStateId, pos: BlockPos, face: Direction, odds: &mut Option<(i32, i32)>) -> ::core::ops::ControlFlow<()> {
    match crate::game::api_values::fnr_framedblocks_like::fire(level, state, pos, face) {
        Some(answer) => {
            *odds = Some(answer);
            ::core::ops::ControlFlow::Break(())
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
