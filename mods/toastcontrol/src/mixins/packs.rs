// Only what isn't about drawing its messages.
fn packs(game: &mut Game<'_>, batch: &mut HudBatch, hidden: bool) -> ::core::ops::ControlFlow<()> {
    game.add_chunk_io_toasts();
    game.add_insecure_chat_toast();
    game.draw_split_hud(batch, hidden);
    ::core::ops::ControlFlow::Break(())
}
