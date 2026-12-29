fn looted(mut drops: Vec<ItemStack>, game: &Game<'_>, pos: [i32; 3]) -> Vec<ItemStack> {
    // Nothing when the block is gone already: then the loot table has seen it.
    if let Some(station) = drops.iter_mut().find(|drop| &*drop.item == ::mod_charginggadgets::STATION)
        && let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get(&(pos[0], pos[1], pos[2]))
        && entity.id() == ::mod_charginggadgets::KIND
    {
        let power = ::mod_charginggadgets::carried(&entity.nbt);
        horizon_client::item_data::apply_components_and_validate(station, &power, game.items());
    }
    drops
}
