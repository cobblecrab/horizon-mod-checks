fn title(game: &Game<'_>, key: (i32, i32, i32)) -> ::core::ops::ControlFlow<Option<String>> {
    match game.world.block_entities.get(&key) {
        Some(BlockEntity::Mod(entity)) if entity.id() == ::mod_charginggadgets::KIND => {
            ::core::ops::ControlFlow::Break(Some(::mod_charginggadgets::TITLE.to_owned()))
        }
        _ => ::core::ops::ControlFlow::Continue(()),
    }
}
