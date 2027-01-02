// An obsidian plate counts the players on it and nobody else. What a plate looks at lies within its own block.
fn only_players(level: &GameLevel<'_>, area: Aabb, query: EntityQuery) -> ::core::ops::ControlFlow<usize> {
    use ::core::ops::ControlFlow::{Break, Continue};
    if query != EntityQuery::Mobs {
        return Continue(());
    }
    let (low, high) = (area.min_position(), area.max_position());
    let pos = BlockPos { x: low.x.floor() as i32, y: low.y.floor() as i32, z: low.z.floor() as i32 };
    let state = api_values::TryIntoApi::try_into_api(&level.block_state(pos)).ok();
    if !state.is_some_and(::mod_framedblocks::only_players_press) {
        return Continue(());
    }
    let within = |(from, to): &&([f64; 3], [f64; 3])| {
        [(low.x, high.x), (low.y, high.y), (low.z, high.z)].iter().enumerate().all(|(axis, (low, high))| from[axis] < *high && to[axis] > *low)
    };
    Break(level.player_box.iter().chain(&level.guest_boxes).filter(within).count())
}
