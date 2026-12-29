fn first_recipes(mut files: Vec<(String, Vec<Vec<u8>>)>) -> Vec<(String, Vec<Vec<u8>>)> {
    let Some(root) = ::mod_geore::recipes::folder() else {
        return files;
    };
    // What can't be read here is read again right after, and reported there.
    if let Ok(enabled) = horizon_mod_package::enabled::EnabledMods::read(&root) {
        let conditions = horizon_world::conditions::LoadConditions::new(enabled.server_ids());
        let overlay = horizon_world::loot::PackOverlay {
            conditions: &conditions,
            files: &files,
            hidden: &[],
        };
        if let Ok(tags) = horizon_items::items::load_tag_lists(&root, "item", &overlay) {
            ::mod_geore::recipes::fill_in(&mut files, &tags);
        }
    }
    files
}
