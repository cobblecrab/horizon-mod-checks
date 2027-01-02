// A cactus, sugar cane, bamboo, big dripleaf, cocoa or chorus plant stands on a frame when it could stand on what is in it.
fn like_stands(level: &GameLevel<'_>, plant: BlockStateId, pos: BlockPos, survives: &mut Option<bool>) -> ::core::ops::ControlFlow<()> {
    if crate::game::api_values::fnr_framedblocks_like::stands(level, plant, pos) {
        *survives = Some(true);
        return ::core::ops::ControlFlow::Break(());
    }
    ::core::ops::ControlFlow::Continue(())
}
