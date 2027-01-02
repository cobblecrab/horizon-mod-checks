fn shelf_told(_done: (), entity: &crate::containers::ModBlockEntity, tag: &mut Option<horizon_core::nbt::Compound>) {
    if entity.id() == "framedblocks:framed_shelf"
        && let Some(tag) = tag
    {
        tag.insert("Items".into(), ::horizon_client::save::encode_items(&entity.items));
        let bottom = entity.nbt.get(&"align_items_to_bottom".into()).cloned();
        tag.insert("align_items_to_bottom".into(), bottom.unwrap_or(horizon_core::nbt::Tag::Byte(0)));
    }
}
