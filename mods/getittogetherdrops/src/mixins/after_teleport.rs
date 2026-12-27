fn after_teleport(value: (), game: &mut Game<'_>, target: Target) {
    if let Target::Item(id) = target {
        super::item_entities::getittogetherdrops::after_a_teleport(game, id);
    }
    value
}
