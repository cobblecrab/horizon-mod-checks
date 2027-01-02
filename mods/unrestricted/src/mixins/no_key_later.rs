fn no_key_later() -> ::core::ops::ControlFlow<()> {
    if ::mod_unrestricted::client::on_unrestricted_server() {
        return ::core::ops::ControlFlow::Break(());
    }
    ::core::ops::ControlFlow::Continue(())
}
