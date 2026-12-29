fn world_recipes(
    mut files: Vec<(String, Vec<Vec<u8>>)>,
    mods: &mods::ModsState,
    stack: &functions::PackStack,
    root: &std::path::Path,
) -> Vec<(String, Vec<Vec<u8>>)> {
    // What can't be read here is read again right after, and reported there.
    let conditions = horizon_mod_package::enabled::EnabledMods::read(root)
        .ok()
        .and_then(|enabled| {
            load_conditions::conditions_for_mods(mods, &enabled, Some(&stack.feature_flags)).ok()
        });
    if let Some(conditions) = conditions {
        let overlay = horizon_world::loot::PackOverlay {
            conditions: &conditions,
            files: &files,
            hidden: &functions::pack_filters(stack),
        };
        if let Ok(tags) = horizon_items::items::load_tag_lists(root, "item", &overlay) {
            ::mod_geore::recipes::fill_in(&mut files, &tags);
        }
    }
    files
}
