fn after_tick(game: &mut Game<'_>, ticked: &FxHashMap<u32, Option<Vec3>>) {
    super::item_entities::getittogetherdrops::after_the_tick(game, ticked);
}
