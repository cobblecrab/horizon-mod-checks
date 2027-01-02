fn anvil(game: &Game<'_>, block: &FallingBlock, pos: [i32; 3]) {
    let anvil = |state| game.res.behaviours().data(state).is(Class::Anvil);
    if anvil(block.state) && !block.damage.cancel_drop && !anvil(game.world.block(pos[0], pos[1], pos[2])) {
        ::mod_placebo::anvil::landing(&game.dim.id(), pos, &game.res.facts().get(block.state).name);
    }
}
