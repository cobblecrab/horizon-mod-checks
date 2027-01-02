fn sign_applies(game: &mut Game<'_>, pos: [i32; 3], held: Option<&ItemStack>) -> ::core::ops::ControlFlow<bool> {
    crate::game::sign_edit::fnr_framedblocks_sign::applies(game, pos, held)
}
