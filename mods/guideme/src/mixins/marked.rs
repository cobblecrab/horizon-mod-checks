fn marked(
    game: &Game<'_>,
    batch: &mut HudBatch,
    name: &str,
    corners: [[f32; 2]; 4],
    translation: [f32; 2],
) -> ::core::ops::ControlFlow<bool> {
    if name != "guideme:marked" {
        return ::core::ops::ControlFlow::Continue(());
    }
    let [[x, y], _, [right, bottom], _] = corners;
    let [dx, dy] = translation;
    batch.text_highlight(&game.gui.atlas, (x + dx, y + dy, right - x, bottom - y), true);
    ::core::ops::ControlFlow::Break(true)
}
