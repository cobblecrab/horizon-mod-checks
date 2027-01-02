// Just before a mob on a screen is drawn. Horizon does this for the villagers in the world, but not for these.
fn dressed(mob: &mut Mob) {
    super::native_hooks::client_player_logging_in::fnr_justenoughprofessions::dress(mob);
}
