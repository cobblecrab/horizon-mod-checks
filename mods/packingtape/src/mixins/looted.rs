fn looted(mut drops: Vec<ItemStack>, game: &Game<'_>, pos: [i32; 3]) -> Vec<ItemStack> {
    for drop in drops.iter_mut().filter(|drop| &*drop.item == "packingtape:packaged_block") {
        // Nothing when the block is gone already: then the loot table has seen it.
        if let Some(held) = game.mod_entity_components(pos) {
            horizon_client::item_data::apply_components_and_validate(drop, &held, game.items());
        }
    }
    drops
}
