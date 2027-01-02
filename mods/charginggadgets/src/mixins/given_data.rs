fn given_data(level: &mut GameLevel<'_>, pos: BlockPos, nbt: &mut horizon_core::nbt::Compound) {
    let block = level.world.block(pos.x, pos.y, pos.z);
    if level.registry.state(block).is_some_and(|state| state.name == ::mod_charginggadgets::STATION) {
        ::mod_charginggadgets::rules::load(nbt);
    }
}
