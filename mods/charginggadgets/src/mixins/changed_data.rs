// Power below 0 makes the original's station refuse the whole change, and the command fails.
fn changed_data(game: &mut Game<'_>, at: &DataRef, tag: &mut Tag) -> ::core::ops::ControlFlow<R<()>> {
    let ours = matches!(
        at,
        DataRef::Block(pos) if matches!(
            game.world.block_entities.get(&(pos[0], pos[1], pos[2])),
            Some(BlockEntity::Mod(entity)) if entity.id() == ::mod_charginggadgets::KIND
        )
    );
    if ours && let Tag::Compound(data) = tag && !::mod_charginggadgets::rules::load(data) {
        return ::core::ops::ControlFlow::Break(Err(err("command.failed", &[])));
    }
    ::core::ops::ControlFlow::Continue(())
}
