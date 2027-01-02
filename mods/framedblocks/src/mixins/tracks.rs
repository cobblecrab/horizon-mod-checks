fn tracks(game: &Game<'_>, cart: Option<u32>, x: i32, y: i32, z: i32) -> ::core::ops::ControlFlow<Option<Rail>> {
    match fnr_framedblocks_tracks::like(game, cart, BlockPos::new(x, y, z)) {
        Some(rail) => ::core::ops::ControlFlow::Break(Some(rail)),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
