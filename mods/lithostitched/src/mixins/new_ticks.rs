// What features of ours want to happen a moment later goes with the chunk's own list, before the game reads that. So it
// waits, is saved and runs just like the ticks of the game's own features.
fn new_ticks(game: &mut Game, key: (i32, i32)) {
    let new = game.world.chunks.get(&key).is_some_and(|chunk| chunk.generated);
    let later = crate::game::world_gen_snapshot::fnr_litho_waiting::take_later(game.dim.id(), key.0, key.1, new);
    if later.is_empty() {
        return;
    }
    let table = &game.res.behaviours().table;
    let mut ticks = [::std::vec::Vec::new(), ::std::vec::Vec::new()];
    let mut marks = ::std::vec::Vec::new();
    for later in later {
        if later.name == crate::game::world_gen_snapshot::fnr_litho_waiting::MARK {
            marks.push(later.at);
            continue;
        }
        let kind = if later.fluid {
            ::horizon_world::fluid::FluidKind::from_name(&later.name).map(|fluid| fluid.tick_type_id())
        } else {
            table.block_by_name(&later.name).map(|block| u32::from(block.0))
        };
        let ::core::option::Option::Some(kind) = kind else { continue };
        ticks[usize::from(later.fluid)].push(::horizon_core::ticks::SavedTick {
            kind: ::horizon_core::ticks::TickTypeId(kind),
            pos: ::horizon_core::position::BlockPos::new(later.at[0], later.at[1], later.at[2]),
            delay: later.delay,
            priority: ::horizon_core::ticks::TickPriority::Normal,
        });
    }
    let [blocks, fluids] = ticks;
    game.world.chunks.mutate_chunk(key, |chunk| {
        let chunk = ::std::sync::Arc::make_mut(chunk);
        // The game does the same with those of its own features.
        chunk.postprocess.extend(marks);
        let saved = ::std::sync::Arc::make_mut(chunk.saved.get_or_insert_default());
        saved.block_ticks.extend(blocks);
        saved.fluid_ticks.extend(fluids);
    });
}
