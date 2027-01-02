// Mods were already asked about this tick.
fn hour_random_again() -> ::core::ops::ControlFlow<()> {
    if crate::game::world_gen_snapshot::fnr_litho_hours::pretends() { ::core::ops::ControlFlow::Break(()) } else { ::core::ops::ControlFlow::Continue(()) }
}
