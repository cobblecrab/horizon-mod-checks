fn hour_slimes(
    game: &Game<'_>,
    call: mod_api::__private::MobSpawnPlacementCheckCall<'_>,
    own: impl FnOnce(&Game<'_>, mod_api::__private::MobSpawnPlacementCheckCall<'_>) -> (),
) {
    if ::mod_lithostitched::atmosphere::any_hours() && call.kind.trim_start_matches("minecraft:") == "slime" {
        let new = crate::game::world_gen_snapshot::fnr_litho_hours::slimes(game, call.reason, [call.pos.x, call.pos.y, call.pos.z], call.default_result);
        if new != call.default_result {
            *call.result = if new { mod_api::SpawnCheck::Succeed } else { mod_api::SpawnCheck::Fail };
        }
    }
    own(game, call)
}
