fn apart_unpacked(game: &mut Game<'_>) {
    let Some((pos, kept)) = ::mod_packingtape::apart::to_fill() else {
        return;
    };
    let Some(::horizon_core::nbt::Tag::Compound(mut data)) = game.block_entity_nbt(pos) else {
        return;
    };
    ::mod_packingtape::apart::merge(&mut data, kept);
    let data = ::horizon_core::nbt::Tag::Compound(data);
    if game.data_block_name(pos) == "minecraft:hopper" {
        // Its items are there already, as for any block.
        let there = game.world.block_entities.stored((pos[0], pos[1], pos[2]));
        game.hoppers.insert(there, crate::game::machines::HopperState::load(&data));
    } else if game.set_pot_data(pos, &data).is_none() {
        game.load_comparator_output(pos, &data);
    }
}
