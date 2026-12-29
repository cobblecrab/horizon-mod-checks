fn no_container(game: &Game<'_>, pos: [i32; 3]) -> ::core::ops::ControlFlow<Option<usize>> {
    match game.world.block_entities.get(&(pos[0], pos[1], pos[2])) {
        Some(BlockEntity::Mod(entity)) if entity.id() == ::mod_charginggadgets::KIND => ::core::ops::ControlFlow::Break(None),
        _ => ::core::ops::ControlFlow::Continue(()),
    }
}
