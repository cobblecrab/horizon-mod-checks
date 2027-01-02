//! What the game knows about this frame, and when it reads its files: `ClientUtil` and the reload listener.
use crate::faces;
use crate::render_state::RenderState;
use mod_api::BlockEntityDrawContext;

/// What is the same for everything drawn in this frame, and the running part of the tick for this one thing.
pub(crate) fn state(draw: &mut dyn BlockEntityDrawContext) -> RenderState {
    let partial_tick = draw.partial();
    let frame = faces::frame(draw);
    let age = frame.game_time as f64 + f64::from(partial_tick);
    RenderState { frame, age, partial_tick, ..RenderState::default() }
}
