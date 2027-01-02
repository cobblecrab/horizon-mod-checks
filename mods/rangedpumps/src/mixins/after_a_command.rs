fn after_a_command(game: &mut Game<'_>, at: (i32, i32, i32)) {
    use ::horizon_client::containers::BlockEntity;
    use ::mod_rangedpumps::{pump, settings};
    let is_ours = matches!(game.world.block_entities.get(&at), Some(BlockEntity::Mod(entity)) if entity.id() == ::mod_rangedpumps::PUMP);
    if is_ours && let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get_mut(&at) {
        let entity = &mut ***entity;
        pump::understand(&mut entity.nbt, &mut entity.data, &settings::get());
    }
}
