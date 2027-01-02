fn sign_empty_hand(game: &mut Game<'_>, pos: [i32; 3]) -> ::core::ops::ControlFlow<()> {
    crate::game::sign_edit::fnr_framedblocks_sign::empty_hand(game, pos)
}
