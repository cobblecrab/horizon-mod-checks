fn names(game: &mut Game<'_>) {
    let kinds = ::mod_geckolib::entity::kinds();
    if kinds.is_empty() {
        return;
    }
    for mob in game.mobs.iter_mut().filter(|mob| kinds.iter().any(|kind| **kind == *mob.kind.id)) {
        // 64 is what a server says as long as nobody changed it.
        if mob.name_tag_distance() == 64.0 {
            mob.set_name_tag_distance(::mod_geckolib::entity::NAME_DISTANCE);
        }
    }
}
