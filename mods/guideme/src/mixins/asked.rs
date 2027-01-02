fn asked(game: &Game<'_>) -> ::core::ops::ControlFlow<bool> {
    match ::mod_guideme::engine::asked() {
        Some(question) => {
            question(&crate::game::native_give_stack::guideme::Inside::new(game));
            ::core::ops::ControlFlow::Break(false)
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
