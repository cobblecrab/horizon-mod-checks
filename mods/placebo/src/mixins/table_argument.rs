fn table_argument(game: &mut Game<'_>) {
    if let Some(commands) = &mut game.native_commands.registered {
        ::mod_placebo::commands::table_argument(&mut commands.tree);
    }
}
