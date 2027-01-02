fn sign_runs(game: &Game<'_>, pos: (i32, i32, i32)) -> ::core::ops::ControlFlow<bool> {
    crate::game::sign_edit::fnr_framedblocks_sign::runs(game, pos)
}
