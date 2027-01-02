fn chest_slots(containers: &Containers<'_>, pos: Pos, blocked_chests: bool) -> ::core::ops::ControlFlow<Option<View>> {
    fnr_framedblocks_chest_slots::view(containers, pos, blocked_chests)
}
