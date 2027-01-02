fn sign_opens(_game: &mut Game<'_>, _pos: (i32, i32, i32), front: bool) -> ::core::ops::ControlFlow<()> {
    crate::game::sign_edit::fnr_framedblocks_sign::opens(front)
}
