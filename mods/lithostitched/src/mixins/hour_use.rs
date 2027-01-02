// A bucket: see `pours`.
fn hour_use(
    game: &mut Game<'_>,
    stack: &ItemStack,
    on_block: bool,
) -> ::core::ops::ControlFlow<Result<horizon_client::first_person::UseResult>> {
    if !crate::game::world_gen_snapshot::fnr_litho_hours::first() {
        return ::core::ops::ControlFlow::Continue(());
    }
    crate::game::world_gen_snapshot::fnr_litho_hours::use_begins();
    let used = game.use_tool(stack, on_block);
    crate::game::world_gen_snapshot::fnr_litho_hours::use_ends();
    ::core::ops::ControlFlow::Break(used)
}
