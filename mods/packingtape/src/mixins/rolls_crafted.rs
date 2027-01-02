fn rolls_crafted(game: &mut Game<'_>, pos: BlockPos) {
    let key = (pos.x, pos.y, pos.z);
    let Some(items) = game.crafter_at(key).map(|crafter| crafter.items.to_vec()) else {
        return;
    };
    // Horizon itself says no to these.
    if items.iter().flatten().any(|stack| game.quarantine_holds(stack)) {
        return;
    }
    let rolls = crate::game::stations::packingtape_rolls::starts(game, [pos.x, pos.y, pos.z], &items);
    if let (Some(rolls), Some(BlockEntity::Crafter(crafter))) = (rolls, game.world.block_entities.get_mut(&key)) {
        for (slot, roll) in crafter.items.iter_mut().zip(rolls) {
            *slot = roll;
        }
    }
}
