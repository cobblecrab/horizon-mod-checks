fn sky_around(
    tables: &horizon_client::animate_tick::AnimateTables,
    engine: &mut horizon_client::particles::ParticleEngine,
    around: &AnimateContext<'_>,
    player: [i32; 3],
    picked: Option<&mut Vec<horizon_client::animate_tick::AnimatePick>>,
    own: impl FnOnce(
        &horizon_client::animate_tick::AnimateTables,
        &mut horizon_client::particles::ParticleEngine,
        &AnimateContext<'_>,
        [i32; 3],
        Option<&mut Vec<horizon_client::animate_tick::AnimatePick>>
    ) -> (),
) {
    let mut biomes = None;
    let new = crate::game::world_gen_snapshot::fnr_litho_sky::around(around, &mut biomes);
    own(tables, engine, new.as_ref().unwrap_or(around), player, picked)
}
