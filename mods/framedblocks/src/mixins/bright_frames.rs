fn bright_frames(game: &mut Game<'_>) {
    // Not the server's own game, that has a thread of its own and draws nothing.
    if !game.native_window() {
        return;
    }
    use ::horizon_world::registry::BlockStateId;
    let world = ::core::cell::RefCell::new(&mut game.world);
    ::mod_framedblocks::draw::around::each(
        |[x, y, z]| world.borrow().block(x, y, z).0 as u32,
        |pos, state| {
            let mut world = world.borrow_mut();
            match state {
                // How much light it lets through is that of the frame in both.
                ::core::option::Option::Some(state) if world.ghost_at(pos) != ::core::option::Option::Some(BlockStateId(state as _)) => {
                    world.set_ghost(pos, BlockStateId(state as _), |_| 0);
                }
                ::core::option::Option::None => {
                    world.end_ghost(pos);
                }
                _ => {}
            }
        },
    );
}
