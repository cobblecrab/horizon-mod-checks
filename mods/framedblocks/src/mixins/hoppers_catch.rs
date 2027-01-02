fn hoppers_catch(game: &mut Game<'_>, item_ticks: &FxHashMap<u32, Option<Vec3>>) {
    fnr_framedblocks_insides::catch_items(game, item_ticks);
}
