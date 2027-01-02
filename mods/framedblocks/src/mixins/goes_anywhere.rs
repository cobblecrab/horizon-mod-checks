fn goes_anywhere(pos: BlockPos, state: BlockStateId) -> ::core::ops::ControlFlow<bool> {
    let at = [pos.x, pos.y, pos.z];
    let known = api_values::TryIntoApi::try_into_api(&state).ok();
    if known.is_some_and(|state| ::mod_framedblocks::goes_anywhere(at, state)) {
        return ::core::ops::ControlFlow::Break(true);
    }
    ::core::ops::ControlFlow::Continue(())
}
