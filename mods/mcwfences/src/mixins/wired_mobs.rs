// At the end of a world's tick, just before the mod hears of it: the mobs that touched a wire are hurt here, the mod does the rest.
fn wired_mobs(game: &mut Game<'_>) {
    let touched = ::mod_mcwfences::pricked();
    if !touched.is_empty() {
        let others = super::super::nonliving_hurt::mcwfences::prick(game, touched, ::mod_mcwfences::HURTS);
        ::mod_mcwfences::prick_later(others);
    }
}
