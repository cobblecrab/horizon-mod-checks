// The same for `/setblock` and `/fill` with things in it, where the same block already was. What goes in is made whole first, so that
// nobody has to read or save it twice: ten thousand frames in one command would stop the game for most of a second.
fn told_by_setblock(game: &mut Game<'_>, pos: [i32; 3], tag: &horizon_core::nbt::Tag) -> ::core::ops::ControlFlow<bool> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static INSIDE: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    let key = (pos[0], pos[1], pos[2]);
    let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get(&key) else {
        return Continue(());
    };
    if INSIDE.get() || !entity.id().starts_with("framedblocks:") {
        return Continue(());
    }
    // Without slots, shapes and what the game itself keeps beside the data, there is nothing for the game to do but to put it there.
    let own = ["Items", "LootTable", "components", "CustomName", "lock", horizon_client::containers::SHAPES_KEY];
    let plain = entity.items.is_empty() && entity.shapes().is_none() && own.iter().all(|name| tag.get(name).is_none());
    let plain = plain && game.mod_container_slots_at(key).is_none();
    let mut tag = tag.clone();
    ::mod_framedblocks::as_read(entity.id(), &mut tag);
    let placed = game.level(game.dim.id()).and_then(|level| ::mod_framedblocks::telling(game, level, pos, &mut tag));
    let changed = if plain && placed.is_some() && let Tag::Compound(data) = &mut tag {
        for name in ["id", "x", "y", "z"] {
            data.remove(&name.into());
        }
        let data = ::core::mem::take(data);
        let empty = Tag::Compound(::core::default::Default::default());
        let beside = game.world.set_block_entity_metadata(key, &empty) | game.world.set_block_name(key, None);
        match game.world.block_entities.get_mut(&key) {
            Some(BlockEntity::Mod(entity)) if entity.nbt != data => {
                entity.nbt = data;
                game.world.mark_dirty((pos[0] >> 4, pos[2] >> 4));
                true
            }
            _ => beside,
        }
    } else {
        INSIDE.set(true);
        let changed = game.load_block_entity_tag(pos, tag);
        INSIDE.set(false);
        changed
    };
    if changed {
        // The game only tells the players near it when the block's state changes too.
        game.block_entity_sync(pos);
    }
    if let Some(placed) = placed {
        placed.settle(game);
    }
    Break(changed)
}
