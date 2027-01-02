// The same for what only commands use: a file with a look that the original refuses isn't there.
fn stored(store: &mut DataStore) {
    for files in [&mut store.item_modifiers, &mut store.predicates] {
        files.retain(|_, json| ::mod_transmog::packs::tidy(json, &|id| mod_api::__private::item_key(id).is_some()));
    }
}
