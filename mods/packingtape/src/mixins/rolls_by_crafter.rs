fn rolls_by_crafter(pos: [i32; 3], result: &mut Option<ItemStack>) {
    crate::game::stations::packingtape_rolls::gives(pos, result);
}
