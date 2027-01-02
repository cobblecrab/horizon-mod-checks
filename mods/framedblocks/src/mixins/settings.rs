fn settings(game: &mut Game<'_>) {
    ::mod_framedblocks::draw::game::set_smooth(game.settings.smooth_lighting);
    crate::game::api_values::fnr_framedblocks_looks::give(&game.worker_context(), game.settings.cutout_leaves);
}
