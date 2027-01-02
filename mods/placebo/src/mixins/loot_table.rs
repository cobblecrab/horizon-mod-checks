// The loot table a command of ours asks for, whole.
fn loot_table(game: &Game<'_>, command: &CommandInvocation) {
    if let Some(id) = ::mod_placebo::commands::wanted(command) {
        ::mod_placebo::commands::found(game.server_loot.get().and_then(|loot| loot.tables().get(&id).cloned()));
    }
}
