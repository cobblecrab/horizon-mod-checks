// A command that names a look which can't be is refused, as the original's codec refuses it: a look is one whole item. One that can be is kept as it keeps it.
fn given(
    game: &Game<'_>,
    id: &String,
    components: &Option<String>,
    count: u32,
) -> ::core::ops::ControlFlow<R<ItemStack>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() || !components.as_deref().is_some_and(|all| all.contains(::mod_transmog::LOOK)) {
        return Continue(());
    }
    let input = ItemInput { id: id.clone(), tag: false, any: false, components: components.clone() };
    ASKED.set(true);
    let made = game.command_item_stack(&input, count);
    ASKED.set(false);
    let mut made = match made {
        Ok(made) => made,
        refused => return Break(refused),
    };
    let Some(look) = made.data().and_then(|data| data.other(::mod_transmog::LOOK)) else { return Break(Ok(made)) };
    match crate::game::lan_crafting::fnr_transmog_menu::whole(game, look) {
        Ok(look) => {
            made.data_mut().set_other(::mod_transmog::LOOK, Some(look));
            Break(Ok(made))
        }
        Err(why) => Break(Err(err("arguments.item.component.malformed", &[&::mod_transmog::LOOK, &why]))),
    }
}
