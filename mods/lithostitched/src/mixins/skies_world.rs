// The function itself again, with this mod's changes among the files of the data packs.
fn skies_world(
    game: &Game,
    root: &::std::path::Path,
    packs: &horizon_world::loot::PackOverlay,
    content: &ResourceSource,
    items: &Items,
    damage: &horizon_world::damage_source::Catalog,
) -> ::core::ops::ControlFlow<Result<BoundWorld>> {
    let again = |packs: &horizon_world::loot::PackOverlay<'_>| game.bind_world_registries(root, packs, content, items, damage);
    match crate::game::world_gen_snapshot::fnr_litho_engine::with_skies(packs, again) {
        ::core::option::Option::Some(bound) => ::core::ops::ControlFlow::Break(bound),
        ::core::option::Option::None => ::core::ops::ControlFlow::Continue(()),
    }
}
