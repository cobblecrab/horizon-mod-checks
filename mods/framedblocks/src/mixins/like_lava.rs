// Whether lava sets fire to a frame: by what is in it.
fn like_lava(level: &GameLevel<'_>, state: BlockStateId, pos: BlockPos, face: Direction, ignites: &mut Option<bool>) -> ::core::ops::ControlFlow<()> {
    match crate::game::api_values::fnr_framedblocks_like::lava(level, state, pos, face) {
        Some(answer) => {
            *ignites = Some(answer);
            ::core::ops::ControlFlow::Break(())
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
