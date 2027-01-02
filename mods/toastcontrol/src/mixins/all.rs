fn all(game: &mut Game<'_>, batch: &mut HudBatch) -> ::core::ops::ControlFlow<()> {
    fnr_toastcontrol::frame(game, batch);
    ::core::ops::ControlFlow::Break(())
}
