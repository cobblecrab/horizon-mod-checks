fn no_key_at_login(game: &mut Game<'_>) -> ::core::ops::ControlFlow<()> {
    if !::mod_unrestricted::client::on_unrestricted_server() {
        return ::core::ops::ControlFlow::Continue(());
    }
    if let Some(remote) = game.remote.as_mut() {
        remote.secure_chat = SecureChat::default();
        remote.signatures = Default::default();
    }
    ::core::ops::ControlFlow::Break(())
}
