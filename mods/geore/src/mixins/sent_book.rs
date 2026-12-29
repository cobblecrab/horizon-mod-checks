fn sent_book(
    game: &mut Game<'_>,
    packet: &horizon_protocol::packets::recipes::RecipeBookAdd,
) -> ::core::ops::ControlFlow<()> {
    use horizon_client::recipe_book::Category;
    use horizon_protocol::packets::recipes::{HolderSet, RecipeBookEntry, RecipeDisplay, SlotDisplay};
    // The numbers of the blast furnace's parts, for the entries that say they go there (`recipes.rs`).
    let moves = |entry: &RecipeBookEntry| {
        let RecipeDisplay::Furnace { ingredient: SlotDisplay::Tag(HolderSet::Items(items)), .. } = &entry.display else {
            return None;
        };
        if items.len() < 2 || items.first() != items.last() {
            return None;
        }
        match Category::from_id(entry.category)? {
            Category::FurnaceBlocks => Some(7),
            Category::FurnaceFood | Category::FurnaceMisc => Some(8),
            _ => None,
        }
    };
    if packet.entries.iter().all(|entry| moves(entry).is_none()) {
        return ::core::ops::ControlFlow::Continue(());
    }
    let mut moved = packet.clone();
    for entry in &mut moved.entries {
        let Some(category) = moves(entry) else {
            continue;
        };
        entry.category = category;
        // The item that said so goes again.
        if let RecipeDisplay::Furnace { ingredient: SlotDisplay::Tag(HolderSet::Items(items)), .. } = &mut entry.display {
            items.pop();
        }
        for taken in entry.requirements.iter_mut().flatten() {
            if let HolderSet::Items(items) = taken {
                items.pop();
            }
        }
    }
    game.remote_recipe_book_add(moved);
    ::core::ops::ControlFlow::Break(())
}
