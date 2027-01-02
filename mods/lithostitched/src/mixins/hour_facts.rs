// Asks the game itself first, see `first`.
fn hour_facts(
    game: &Game<'_>,
    x: i32,
    y: i32,
    z: i32,
) -> ::core::ops::ControlFlow<BiomeFacts> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let own = game.biome_facts(x, y, z);
    ::core::ops::ControlFlow::Break({
        let mut own = own;
        own.full_moon = crate::game::world_gen_snapshot::fnr_litho_hours::moon(game, [x, y, z], usize::from(!own.full_moon)) == 0;
        own
    })
}
