fn rolls_made(game: &Game<'_>, kind: StationKind, menu: &mut Menu, changed: bool, cancelled: bool) {
    crate::game::stations::packingtape_rolls::made(game, kind, menu, changed, cancelled);
}
