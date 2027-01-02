// A fire on a frame with netherrack in it doesn't go out.
fn like_feeds_fire(level: &GameLevel<'_>, state: BlockStateId, pos: BlockPos, source: &mut Option<bool>) -> ::core::ops::ControlFlow<()> {
    match crate::game::api_values::fnr_framedblocks_like::feeds_fire(level, state, pos) {
        Some(answer) => {
            *source = Some(answer);
            ::core::ops::ControlFlow::Break(())
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
