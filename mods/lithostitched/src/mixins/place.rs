// `/place structure`, as the game's own, but the structure may be one of this mod's.
fn place(game: &mut Game, id: &str, ctx: &Context) -> ::core::ops::ControlFlow<R<i32>> {
    if id == "place.jigsaw" {
        // The game does this itself. Only the pieces are asked for beforehand: they are the same each time.
        if let (
            ::core::option::Option::Some(Arg::Resource(pool)),
            ::core::option::Option::Some(Arg::Resource(target) | Arg::Str(target)),
            ::core::option::Option::Some(Arg::Int(depth)),
            ::core::result::Result::Ok(pos),
        ) = (ctx.get("pool"), ctx.get("target"), ctx.get("max_depth"), game.place_pos(ctx, "position"))
            && game.ui.registries.ids("minecraft:worldgen/template_pool").contains(pool)
        {
            crate::game::world_gen_snapshot::fnr_litho_structures::jigsaw_comes(game, pool, target, *depth, pos, false);
        }
        return ::core::ops::ControlFlow::Continue(());
    }
    if id == "place.feature" {
        return ::core::ops::ControlFlow::Continue(());
    }
    let ::core::option::Option::Some(Arg::Resource(structure)) = ctx.get("structure").cloned() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    if !game.ui.registries.ids("minecraft:worldgen/structure").contains(&structure) {
        return ::core::ops::ControlFlow::Continue(());
    }
    let pos = match game.place_pos(ctx, "pos") {
        ::core::result::Result::Ok(pos) => pos,
        ::core::result::Result::Err(error) => return ::core::ops::ControlFlow::Break(::core::result::Result::Err(error)),
    };
    let ::core::option::Option::Some(terrain) = game.end.locator() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let chunk = ::horizon_core::position::ChunkPos::new(pos[0] >> 4, pos[2] >> 4);
    let start = crate::game::world_gen_snapshot::fnr_litho_structures::for_command(game.dim.id(), chunk, || {
        terrain.structure_start(&structure, chunk.x, chunk.z)
    });
    let failed = || ::core::ops::ControlFlow::Break(::core::result::Result::Err(err("commands.place.structure.failed", &[])));
    let ::core::option::Option::Some(start) = start else {
        return failed();
    };
    let (min, max) = (start.bounding_box.min, start.bounding_box.max);
    if let ::core::result::Result::Err(error) =
        game.place_check_loaded([min[0] >> 4, min[2] >> 4], [max[0] >> 4, max[2] >> 4])
    {
        return ::core::ops::ControlFlow::Break(::core::result::Result::Err(error));
    }
    let (bottom, top) = (game.world.shape.min_y, game.world.shape.max_y() - 1);
    crate::game::world_gen_snapshot::fnr_litho_pieces::structure_comes(&start, bottom, top);
    let (placed, entities) = game.with_level(|b, level, ticks| b.place_structure(level, ticks, &start));
    for entity in entities {
        game.spawn_entity_from_nbt(Tag::Compound(entity));
    }
    if !placed {
        return failed();
    }
    game.feedback(Text::translate(
        "commands.place.structure.success",
        &[Text::literal(structure), num(pos[0]), num(pos[1]), num(pos[2])],
    ));
    ::core::ops::ControlFlow::Break(::core::result::Result::Ok(1))
}
