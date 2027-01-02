// Nothing but a book goes into a framed bookshelf, also with `/item`: `ChiseledBookShelfBlockEntity.setItem`. Horizon knows its own bookshelf there.
fn only_books(game: &Game<'_>, pos: [i32; 3], stack: &Option<ItemStack>) -> ::core::ops::ControlFlow<bool> {
    let [x, y, z] = pos;
    use ::core::ops::ControlFlow::{Break, Continue};
    use crate::game::api_values::TryIntoApi;
    let Some(stack) = stack else { return Continue(()) };
    let books = matches!(game.world.block_entities.get(&(x, y, z)), Some(BlockEntity::Mod(_)))
        && game.world.block(x, y, z).try_into_api().is_ok_and(::mod_framedblocks::insides::keeps_books);
    if books && !game.is_bookshelf_book(stack) { Break(true) } else { Continue(()) }
}
