fn hour_hive(
    own: bool,
    at: [i32; 3],
    hive: &GameHive<'_, '_>,
) -> bool {
    crate::game::world_gen_snapshot::fnr_litho_hours::bees_stay_at(hive.game, at, own)
}
