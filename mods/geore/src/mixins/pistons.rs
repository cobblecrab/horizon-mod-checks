fn pistons(game: &Game<'_>) {
    if ::mod_geore::settings::pistons_changed() {
        game.resolve_piston_reactions();
    }
}
