fn rolls_by_command(game: &Game<'_>, conn: u32, result: Option<ItemStack>) -> Option<ItemStack> {
    let made = game.lan.as_ref().and_then(|host| host.hub.guest(conn)).and_then(|guest| {
        crate::game::stations::packingtape_rolls::by_hand(game, guest.uuid, &guest.craft_grid)
    });
    made.or(result)
}
