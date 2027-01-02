fn as_system_messages(game: &mut Game<'_>) -> ::core::ops::ControlFlow<()> {
    use crate::game::native_server_packets::fnr_unrestricted_chat as chat;
    if let Some(on) = ::mod_unrestricted::settings::converts_now() {
        chat::hold(on);
    }
    if !::mod_unrestricted::settings::converts() {
        return ::core::ops::ControlFlow::Continue(());
    }
    chat::send_held(game);
    ::core::ops::ControlFlow::Break(())
}
