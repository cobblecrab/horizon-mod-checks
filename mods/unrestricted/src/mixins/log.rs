fn log_line(level: &str, message: &str) -> ::core::ops::ControlFlow<()> {
    match message.strip_prefix("[Not Secure] ") {
        Some(line) => {
            log_from("Server thread", level, line);
            ::core::ops::ControlFlow::Break(())
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
