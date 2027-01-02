// Stable, so what's alike keeps the order of the names.
fn brewing_order(stations: &mut horizon_client::stations::StationData) {
    let recipes = &mut stations.brewing.recipes;
    let ours = |id: &str| id.starts_with("placebo:");
    if recipes.iter().any(|recipe| ours(&recipe.id)) {
        recipes.sort_by_key(|recipe| {
            let changes = !recipe.input.items.contains(&*recipe.output.item);
            ::mod_placebo::mixes::rank(&recipe.id, changes)
        });
    }
}
