// The game's own, with nothing to wait for and another place to keep the message.
fn worlds(game: &mut Game<'_>) -> ::core::ops::ControlFlow<()> {
    crate::title::apply_fetched_account_properties();
    game.refresh_chat_abilities();
    let pending = game.title.as_mut().and_then(|title| {
        title.poll_backup();
        title.take_pending_toast()
    });
    if let Some(toast) = pending.and_then(|toast| game.add_system_toast(toast)) {
        crate::game::native_hooks::client_toasts::fnr_toastcontrol::world(toast);
    }
    ::core::ops::ControlFlow::Break(())
}
