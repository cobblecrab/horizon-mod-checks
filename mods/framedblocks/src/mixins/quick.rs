// Only as long as somebody could walk through a frame does the game look into every one: src/quick.rs.
fn quick(game: &mut Game<'_>) {
    if let Some(table) = crate::game::api_values::fnr_framedblocks_quick::table(&game.res.core.collision) {
        game.collision = table;
    }
}
