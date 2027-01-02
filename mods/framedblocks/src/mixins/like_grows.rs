// A plant stands on a frame when it could stand on what is in it.
fn like_grows(level: &GameLevel<'_>, plant: BlockStateId, ground: BlockStateId, pos: BlockPos, sustains: &mut Option<bool>) -> ::core::ops::ControlFlow<()> {
    if crate::game::api_values::fnr_framedblocks_like::grows(level, plant, ground, pos) {
        *sustains = Some(true);
        return ::core::ops::ControlFlow::Break(());
    }
    ::core::ops::ControlFlow::Continue(())
}
