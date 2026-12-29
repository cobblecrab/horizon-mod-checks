fn came_at_once(game: &Game<'_>) {
    let full = |x, z| game.tickets.loading_level(x, z) <= horizon_client::ticket_levels::FULL;
    let now = ::mod_wits::kept::tick(game.world.game_time, game.settings.render_distance);
    ::mod_wits::kept::settle(&game.save.root, game.dim.id(), now, full);
}
