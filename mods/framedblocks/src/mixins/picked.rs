// An item picked with Ctrl has what is in the frame once, as components.
fn picked(_done: (), game: &Game<'_>, pos: [i32; 3], stack: &mut ItemStack) {
    crate::game::block_items::fnr_framedblocks_picked::tidy(game, pos, stack);
}
