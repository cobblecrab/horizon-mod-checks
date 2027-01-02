fn link_drawn(game: &Game<'_>, batch: &mut HudBatch) -> ::core::ops::ControlFlow<()> {
    let asked = game.link_prompt.as_deref();
    let ours = ::mod_guideme::spoken::asking(asked);
    let Some(url) = asked.filter(|_| ours) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    horizon_client::widgets::cover_frame();
    horizon_client::widgets::begin_screen(|| {
        let title = super::screen_info::tr("chat.link.confirmTrusted", &[]);
        super::screen_info::confirm("chat/confirm_link", &title, url)
    });
    let atlas = &game.gui.atlas;
    let (w, h) = (batch.width, batch.height);
    horizon_client::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, game.player.is_some());
    let labels = ["chat.link.open", "chat.copy", "gui.cancel"].map(|key| Text::translate(key, &[]));
    let mut layout = game.link_prompt_layout(url, (w, h));
    layout.declare_no(2);
    layout.draw(batch, atlas, game.cursor.pixel(), &labels);
    ::core::ops::ControlFlow::Break(())
}
