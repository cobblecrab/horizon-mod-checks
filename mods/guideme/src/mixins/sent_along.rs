fn sent_along(id: &str) -> ::core::ops::ControlFlow<bool> {
    if id == "native_mod_command" && ::mod_guideme::commands::about_players() {
        return ::core::ops::ControlFlow::Break(true);
    }
    ::core::ops::ControlFlow::Continue(())
}
