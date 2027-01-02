fn owner_before(game: &mut Game<'_>) {
    if !game.level_pass.packets_drained
        && let Some(host) = game.lan.as_mut()
    {
        crate::game::lan::fnr_imfast::lend(&mut host.hub);
    }
}
