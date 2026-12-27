fn own_book(mut book: Book) -> Book {
    use horizon_client::recipe_book::Category;
    for entry in &mut book.entries {
        let category = match entry.category {
            Category::FurnaceBlocks => Category::BlastBlocks,
            Category::FurnaceFood | Category::FurnaceMisc => Category::BlastMisc,
            _ => continue,
        };
        if ::mod_geore::recipes::in_blast_book(&entry.id) {
            entry.category = category;
        }
    }
    book
}
