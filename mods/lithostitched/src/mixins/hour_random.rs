fn hour_random(
    own: (),
    level: &mut GameLevel<'_>,
    ticks: &mut Ticks,
    pos: horizon_core::position::BlockPos,
    state: &BlockStateId,
    handled: &mut bool,
) -> () {
    if !*handled {
        *handled = crate::game::world_gen_snapshot::fnr_litho_hours::ticks(level, ticks, pos, *state, true);
    }
    own
}
