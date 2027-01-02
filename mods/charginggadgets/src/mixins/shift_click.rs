fn shift_click(game: &mut Game<'_>, pos: Pos, slot: usize) -> ::core::ops::ControlFlow<bool> {
    let (x, y, z) = pos;
    if ::mod_charginggadgets::quick_move(game, [x, y, z], slot) {
        return ::core::ops::ControlFlow::Break(true);
    }
    ::core::ops::ControlFlow::Continue(())
}
