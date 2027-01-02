fn hour_predict(
    game: &mut Game<'_>,
    stack: &ItemStack,
    own: impl FnOnce(&mut Game<'_>, &ItemStack) -> (bool, Option<DryChanges>, Vec<DrySound>),
) -> (bool, Option<DryChanges>, Vec<DrySound>) {
    crate::game::world_gen_snapshot::fnr_litho_hours::use_begins();
    let used = own(game, stack);
    crate::game::world_gen_snapshot::fnr_litho_hours::use_ends();
    used
}
