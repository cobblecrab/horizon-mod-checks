fn served(game: &mut Game<'_>) -> ::core::ops::ControlFlow<Result<(), PlayerDataRefusal>> {
    match ::mod_guideme::engine::ordered() {
        Some(order) => {
            order(&mut crate::game::native_give_stack::guideme::Serving::new(game));
            ::core::ops::ControlFlow::Break(Ok(()))
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
