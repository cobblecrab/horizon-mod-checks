// The same in each of Macaw's mods: change tools/macaw/shared, then run tools/macaw/generate.py.
// What the recipe book's search finds among this mod's items: they are found by every line they show, as in the original.
// Horizon looks only at what the item's own file says. The rest of what it found stays as it is.
fn searching(value: View, game: &mut Game<'_>, ui: &RecipeUi, book_type: BookType) -> View {
    let (Some(book), Some(query)) = (ui.book.as_ref(), ui.search.as_ref().map(|search| &search.value)) else {
        return value;
    };
    if query.is_empty() {
        return value;
    }
    let tab = ui.tab.filter(|tab| value.tabs.contains(tab)).unwrap_or(Tab::Search);
    let filtering = game.book_filtering(book_type);
    let (width, height) = game.book_grid();
    let selected = |entry: &Entry| book_type != BookType::Crafting || entry.fits(width, height);
    let (available, mut scratch) = (game.book_available(book_type), CraftScratch::default());
    let mut found = value.buttons.into_iter().peekable();
    let mut buttons = Vec::new();
    for collection in ui.client.collections(book, book_type, tab) {
        let button = found.next_if(|button| button.entries.iter().all(|(entry, _)| collection.entries.contains(entry)));
        let mut results = collection.entries.iter().flat_map(|&entry| book.entries[entry].results());
        if !results.any(|result| result.item.starts_with("mcwtrpdoors:")) {
            buttons.extend(button);
            continue;
        }
        if !book.collection_matches(&collection.entries, query, &|stack| game.creative_search_tooltip_lines(stack)) {
            continue;
        }
        let entries = collection.entries.iter().map(|&entry| (entry, &book.entries[entry]));
        let entries: Vec<_> = entries
            .filter(|(_, recipe)| selected(recipe))
            .map(|(entry, recipe)| (entry, book.can_craft_with(recipe, &available, &mut scratch)))
            .filter(|(_, craftable)| *craftable || !filtering)
            .collect();
        if !entries.is_empty() {
            buttons.push(Button { entries });
        }
    }
    View { tabs: value.tabs, buttons }
}
