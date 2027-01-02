// What a command writes into a block is read as the original reads it. A table keeps one byte of fuel, a name that is one, and nothing else.
// In a chest and the like every look is one whole item.
fn loaded(
    game: &Game<'_>,
    pos: Pos,
    tag: &Tag,
) -> ::core::ops::ControlFlow<Option<(Pos, BlockEntity)>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    use crate::game::api_values::TryIntoApi as _;
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() {
        return Continue(());
    }
    let table = &*game.res.facts().get(game.world.block(pos.0, pos.1, pos.2)).name == "transmog:transmogrification_table";
    let tidied = crate::game::lan_crafting::fnr_transmog_menu::tidied(game, tag);
    let mut saved = match (tidied, table) {
        (Some(saved), _) => saved,
        (None, true) => tag.clone(),
        (None, false) => return Continue(()),
    };
    if table && let Tag::Compound(saved) = &mut saved {
        ::mod_transmog::tidy(saved);
        let is_a_name = |name| game.text_from_nbt(name).try_into_api().is_ok_and(|text| text.is_some());
        if saved.get(&"CustomName".into()).is_some_and(|name| !is_a_name(name)) {
            saved.remove(&"CustomName".into());
        }
    }
    ASKED.set(true);
    let read = game.decode_block_entity_at(pos, &saved);
    ASKED.set(false);
    Break(read)
}
