fn no_report_button(game: &mut Game<'_>, batch: &mut horizon_client::hud::HudBatch) -> ::core::ops::ControlFlow<()> {
    let cursor = game.cursor.pixel();
    let view = game.social_view();
    horizon_client::widgets::begin_screen(|| {
        horizon_client::widgets::ScreenInfo::new("social", horizon_client::social_screen::TITLE)
    });
    horizon_client::social_screen::draw_background(batch, &game.gui.atlas, true);
    game.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
    let start = batch.vertices.len();
    let tooltip = horizon_client::social_screen::draw_contents(
        batch,
        &game.gui.atlas,
        cursor,
        &view,
        &mut game.social.search,
        &mut game.social.tooltip,
    );
    if let Some(button) = game.gui.atlas.sprites.get("gui/sprites/social_interactions/report_button_disabled") {
        for quad in batch.vertices[start..].chunks_mut(6) {
            let middle = |axis: usize| quad.iter().map(|vertex| vertex.uv[axis]).sum::<f32>() / quad.len() as f32;
            let (u, v) = (middle(0), middle(1));
            if button.u0 < u && u < button.u1 && button.v0 < v && v < button.v1 {
                quad.iter_mut().for_each(|vertex| vertex.color = 0);
            }
        }
    }
    game.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Foreground);
    let of_the_button = Text::translate("gui.socialInteractions.tooltip.report.disabled", &[]);
    if let Some(tooltip) = tooltip.filter(|tooltip| *tooltip != of_the_button) {
        horizon_client::ui::tooltip(batch, &game.gui.atlas, &[tooltip], cursor);
    }
    ::core::ops::ControlFlow::Break(())
}
