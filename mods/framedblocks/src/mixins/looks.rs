fn looks(context: Arc<WorkerContext>, game: &Game<'_>) -> Arc<WorkerContext> {
    let context = crate::game::api_values::fnr_framedblocks_looks::bright(context, game.res.facts(), &game.pack.source);
    crate::game::api_values::fnr_framedblocks_looks::give(&context, game.settings.cutout_leaves);
    ::mod_framedblocks::draw::game::set_smooth(game.settings.smooth_lighting);
    context
}
