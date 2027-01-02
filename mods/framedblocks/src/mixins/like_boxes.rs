// The crumbs of a frame come from all of it.
fn like_boxes(game: &Game<'_>, pos: [i32; 3], state: BlockStateId) -> ::core::ops::ControlFlow<Vec<[f64; 6]>> {
    match crate::game::api_values::fnr_framedblocks_like::crumb_boxes(game, state, pos) {
        Some(boxes) => ::core::ops::ControlFlow::Break(boxes),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
