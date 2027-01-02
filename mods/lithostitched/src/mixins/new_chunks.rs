// Gives new land what its features and buildings have in them, now that their chunk is there. Also what a command left
// in a chunk that was there already.
fn new_chunks(game: &mut Game) {
    let elsewhere = crate::game::world_gen_snapshot::fnr_litho_waiting::is_elsewhere();
    let dimension = elsewhere.as_deref().unwrap_or(game.dim.id()).to_owned();
    let mut chunks = game.world.loaded_chunks.clone();
    crate::game::world_gen_snapshot::fnr_litho_hours::lists(game, !chunks.is_empty());
    let mut now = ::std::vec::Vec::new();
    for [x, z] in crate::game::world_gen_snapshot::fnr_litho_waiting::fresh(&dimension) {
        let is_there = game.world.chunks.contains_key(&(x, z));
        if is_there && !chunks.iter().any(|chunk| (chunk.0, chunk.1) == (x, z)) {
            chunks.push((x, z, true));
            // The chunk's own list was read long ago.
            now.extend(crate::game::world_gen_snapshot::fnr_litho_waiting::take_later(&dimension, x, z, true));
        }
    }
    if elsewhere.is_none() {
        for later in crate::game::world_gen_snapshot::fnr_litho_waiting::perhaps(&dimension) {
            if game.world.chunks.contains_key(&(later.at[0] >> 4, later.at[2] >> 4)) {
                now.push(later);
            } else {
                crate::game::world_gen_snapshot::fnr_litho_waiting::no_clock(later.at);
            }
        }
    }
    for later in now {
        let at = ::horizon_core::position::BlockPos::new(later.at[0], later.at[1], later.at[2]);
        let block = game.res.behaviours().table.block_by_name(&later.name);
        game.with_level(|_, level, ticks| {
            let now = ::horizon_world::level::LevelAccess::game_time(level);
            if later.fluid {
                if let ::core::option::Option::Some(fluid) = ::horizon_world::fluid::FluidKind::from_name(&later.name) {
                    let _ = ticks.schedule_fluid(now, at, fluid, later.delay);
                }
            } else if let ::core::option::Option::Some(block) = block {
                let normal = ::horizon_core::ticks::TickPriority::Normal;
                let _ = ticks.schedule_block(now, at, block, later.delay, normal);
            }
        });
    }
    for (x, z, new) in chunks {
        let (entities, creatures) = crate::game::world_gen_snapshot::fnr_litho_waiting::take(&dimension, x, z, new);
        for (at, entity) in entities {
            game.load_block_entity_data((at[0], at[1], at[2]), &::horizon_core::nbt::Tag::Compound(entity));
        }
        if creatures.is_empty() {
            continue;
        }
        let creatures = creatures.into_iter().map(::horizon_core::nbt::Tag::Compound);
        if elsewhere.is_some() {
            game.world.queue_entity_nbt((x, z), creatures.collect());
        } else {
            for creature in creatures {
                game.spawn_entity_from_nbt(creature);
            }
        }
    }
}
