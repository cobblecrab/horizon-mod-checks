// What `/place structure` does, for other mods that ask the game for it.
fn place_for_mod(game: &mut Game, structure: &str, pos: [i32; 3]) -> ::core::ops::ControlFlow<Option<bool>> {
    let known = game.ui.registries.ids("minecraft:worldgen/structure").iter().any(|id| id == structure);
    let ::core::option::Option::Some(terrain) = game.end.locator().filter(|_| known) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let chunk = ::horizon_core::position::ChunkPos::new(pos[0] >> 4, pos[2] >> 4);
    let start = crate::game::world_gen_snapshot::fnr_litho_structures::for_command(game.dim.id(), chunk, || {
        terrain.structure_start(structure, chunk.x, chunk.z)
    });
    let ::core::option::Option::Some(start) = start else {
        return ::core::ops::ControlFlow::Break(::core::option::Option::Some(false));
    };
    let (min, max) = (start.bounding_box.min, start.bounding_box.max);
    for x in (min[0] >> 4)..=(max[0] >> 4) {
        for z in (min[2] >> 4)..=(max[2] >> 4) {
            if !game.world.chunks.contains_key(&(x, z)) {
                return ::core::ops::ControlFlow::Break(::core::option::Option::Some(false));
            }
        }
    }
    let (bottom, top) = (game.world.shape.min_y, game.world.shape.max_y() - 1);
    crate::game::world_gen_snapshot::fnr_litho_pieces::structure_comes(&start, bottom, top);
    let (placed, entities) = game.with_level(|b, level, ticks| b.place_structure(level, ticks, &start));
    for entity in entities {
        game.spawn_entity_from_nbt(Tag::Compound(entity));
    }
    let _ = game.process_level_events();
    ::core::ops::ControlFlow::Break(::core::option::Option::Some(placed))
}
