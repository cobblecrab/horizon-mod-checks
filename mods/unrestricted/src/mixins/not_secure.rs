fn not_secure(signed: bool, timestamp: i64) -> ::core::ops::ControlFlow<ChatTrust> {
    if ::mod_unrestricted::client::hides_not_secure() {
        // As in the function itself: five minutes, and two more.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let until = timestamp.saturating_add(horizon_protocol::secure_chat::EXPIRES_AFTER_SERVER + 2 * 60 * 1000);
        if !signed || now > until {
            return ::core::ops::ControlFlow::Break(ChatTrust::Secure);
        }
    }
    ::core::ops::ControlFlow::Continue(())
}
