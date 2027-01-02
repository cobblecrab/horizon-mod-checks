fn looks(
    shared: Arc<horizon_client::item_render::ItemRenderer>,
    root: &horizon_assets::resource_source::ResourceRoot,
) -> Arc<horizon_client::item_render::ItemRenderer> {
    use horizon_assets::item_model::{ItemModelNode, ModelLeaf};
    let mut shared = shared;
    let files: Vec<Vec<u8>> = root
        .source()
        .list("assets/")
        .into_iter()
        .filter(|name| name.split('/').nth(2) == Some("guideme_guides") && name.ends_with(".json"))
        .filter_map(|name| root.source().read(&name).ok())
        .collect();
    let wanted = ::mod_guideme::item::looks(files.iter().map(Vec::as_slice));
    // Nobody else holds it yet.
    let Some(renderer) = Arc::get_mut(&mut shared) else {
        return shared;
    };
    // A server draws nothing and has no looks at all.
    if wanted.is_empty() || renderer.models.definitions.is_empty() {
        return shared;
    }
    let mut used = Vec::new();
    for item in renderer.models.definitions.values() {
        item.model.dependencies(&mut used);
    }
    let used: std::collections::HashSet<String> = used.into_iter().collect();
    let item = renderer.models.definitions.get_mut(::mod_guideme::item::ITEM);
    if let Some(ItemModelNode::Registered { models, .. }) = item.map(|item| &mut item.model) {
        for name in wanted {
            // The original only finds a look that something else in the game uses too, and shows the pink and black one
            // for any other. Those of blocks are used by the blocks.
            let there = used.contains(&name) || name.contains(":block/");
            let model = if there { name.clone() } else { horizon_assets::resolve::MISSING_MODEL.to_owned() };
            models.push((name, ItemModelNode::Model(ModelLeaf { model, transformation: None, tints: Vec::new() })));
        }
    }
    shared
}
