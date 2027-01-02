// A frame that is hit: a crumb of each half, and of what covers it.
fn like_crack(game: &mut Game<'_>, pos: [i32; 3], face: [i32; 3], state: BlockStateId) -> ::core::ops::ControlFlow<()> {
    if crate::game::api_values::fnr_framedblocks_like::hit(game, pos, face, state) {
        ::core::ops::ControlFlow::Break(())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
