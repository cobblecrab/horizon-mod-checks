fn only_here() -> ::core::ops::ControlFlow<Vec<PlayerRef>> {
    match ::mod_guideme::commands::about_players() {
        true => ::core::ops::ControlFlow::Break(Vec::new()),
        false => ::core::ops::ControlFlow::Continue(()),
    }
}
