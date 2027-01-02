// New settings can give a sleeping pump something to do, such as a longer range. Changing settings happens so rarely that
// looking through all block entities costs nothing that anybody notices.
fn wake_pumps(game: &mut Game<'_>) {
    if !::mod_rangedpumps::settings_are_new() {
        return;
    }
    let entities = &mut game.world.block_entities;
    let sleeping: Vec<_> = entities
        .entries()
        .filter(|(pos, entity)| {
            matches!(entity, BlockEntity::Mod(entity) if entity.id() == ::mod_rangedpumps::PUMP) && entities.is_asleep(pos)
        })
        .map(|(pos, _)| *pos)
        .collect();
    for pos in sleeping {
        entities.wake(&pos);
    }
}
