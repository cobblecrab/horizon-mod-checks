fn in_flowing_water(level: &GameLevel<'_>, ticks: &Ticks, state: BlockStateId, context: &PlacementContext, fluid: FluidState, answer: &mut Option<Option<BlockStateId>>) -> ::core::ops::ControlFlow<()> {
    // Horizon doesn't ask a mod in flowing water or lava: those have no name since 26.4. To a frame they're the same as no water.
    let flows = native_world_read::api_fluid_state(fluid).is_none();
    let ours = |state| api_values::TryIntoApi::try_into_api(state).ok().is_some_and(::mod_framedblocks::is_ours);
    if flows && ours(&state) {
        LevelAccess::before_state_for_placement(level, ticks, state, context, FluidState::EMPTY, answer);
        return ::core::ops::ControlFlow::Break(());
    }
    ::core::ops::ControlFlow::Continue(())
}
