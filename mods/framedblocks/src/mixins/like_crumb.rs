// The crumbs of a frame look like what is in it.
fn like_crumb(game: &Game<'_>, state: BlockStateId, pos: [i32; 3]) -> ::core::ops::ControlFlow<Option<(String, u32)>> {
    match crate::game::api_values::fnr_framedblocks_like::crumb(game, state, pos) {
        Some(answer) => ::core::ops::ControlFlow::Break(answer),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
