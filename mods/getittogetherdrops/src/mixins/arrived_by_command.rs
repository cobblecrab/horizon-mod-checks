fn arrived_by_command(value: (), game: &mut Game<'_>, along: &Along) {
    crate::game::item_entities::getittogetherdrops::arrived_in(game, along.to);
    value
}
