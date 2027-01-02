fn no_chat_keys(mut net: NetConfig) -> NetConfig {
    if net.secure_chat.as_ref().is_some_and(|chat| chat.enforce) {
        net.secure_chat = None;
    }
    net
}
