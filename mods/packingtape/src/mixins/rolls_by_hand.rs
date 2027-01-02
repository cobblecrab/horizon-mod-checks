fn rolls_by_hand(game: &Game<'_>, player: u128, menu: &horizon_client::menu::Menu, result: Option<ItemStack>) -> Option<ItemStack> {
    crate::game::stations::packingtape_rolls::by_hand(game, player, menu.crafting_inputs()).or(result)
}
