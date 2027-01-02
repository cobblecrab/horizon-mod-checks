// What `/data` and `/execute store` write into a frame is read like in the original: what can't be in there is left out, and the
// block's shape follows. Horizon tells a mod only when a new block with its things comes into the world.
fn told_by_data(game: &mut Game<'_>, at: &DataRef, tag: &Tag) -> ::core::ops::ControlFlow<R<()>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static INSIDE: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    let DataRef::Block(pos) = at else {
        return Continue(());
    };
    let ours = matches!(
        game.world.block_entities.get(&(pos[0], pos[1], pos[2])),
        Some(BlockEntity::Mod(entity)) if entity.id().starts_with("framedblocks:")
    );
    if INSIDE.get() || !ours {
        return Continue(());
    }
    let mut tag = tag.clone();
    if let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get(&(pos[0], pos[1], pos[2])) {
        ::mod_framedblocks::as_read(entity.id(), &mut tag);
    }
    // Horizon does its own work first, by the same function.
    INSIDE.set(true);
    let done = game.set_data_of(at, tag);
    INSIDE.set(false);
    if done.is_ok()
        && let Some(level) = game.level(game.dim.id())
    {
        ::mod_framedblocks::told(game, level, *pos);
    }
    Break(done)
}
