fn aimed_at(game: &mut Game<'_>) {
    if !::mod_measurements::follows() {
        return;
    }
    // `LocalPlayer.pick`: the entity before the block counts, also when it's too far away to be hit. Then it's nothing.
    let block = game.pick().filter(|_| {
        let (blocks, entities) = (game.block_interaction_range(), game.entity_interaction_range());
        if blocks <= entities {
            return true;
        }
        game.entity_reach_override.set(Some(blocks));
        let hidden = game.crosshair_entity(true).is_some() || game.crosshair_entity(false).is_some();
        game.entity_reach_override.set(None);
        !hidden
    });
    let block = block.filter(|_| game.pick_entity_hit_at().is_none());
    ::mod_measurements::aimed_at(block.map(|hit| hit.pos));
}
