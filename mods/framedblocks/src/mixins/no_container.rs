// In Java these three aren't a `Container`, so `/item`, `/loot insert` and `execute if items` don't work on them. Horizon takes every mod's block
// with slots for one. The hopper, the shelf and the bookshelf are one in Java too.
fn no_container(game: &Game<'_>, pos: [i32; 3]) -> ::core::ops::ControlFlow<Option<usize>> {
    const NONE: [&str; 3] = ["framedblocks:framed_chest", "framedblocks:framed_secret_storage", "framedblocks:powered_framing_saw"];
    match game.world.block_entities.get(&(pos[0], pos[1], pos[2])) {
        Some(BlockEntity::Mod(entity)) if NONE.contains(&entity.id()) => ::core::ops::ControlFlow::Break(None),
        _ => ::core::ops::ControlFlow::Continue(()),
    }
}
