fn faces(game: &Game<'_>, draw: &mut BlockEntityDraw) -> ::core::ops::ControlFlow<bool> {
    match ::mod_geckolib::faces::take() {
        Some(ask) => ::core::ops::ControlFlow::Break(crate::game::native_block_entity_draw::fnr_geckolib_faces::answer(game, draw, ask)),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
