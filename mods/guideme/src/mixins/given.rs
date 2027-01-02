// A command that makes an item with a guide: a name that can't be is refused, and `book` is kept as `minecraft:book`, as the
// original's codec does. Horizon keeps whatever was typed.
fn given(
    game: &Game<'_>,
    id: &String,
    components: &Option<String>,
    count: u32,
) -> ::core::ops::ControlFlow<R<ItemStack>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    const GUIDE: &str = "guideme:guide_id";
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() || !components.as_deref().is_some_and(|all| all.contains(GUIDE)) {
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
    let Some(guide) = made.data().and_then(|data| data.other(GUIDE)) else { return Break(Ok(made)) };
    match ::mod_guideme::item::kept(guide) {
        Ok(guide) => {
            made.data_mut().set_other(GUIDE, Some(guide));
            Break(Ok(made))
        }
        // The mixin `pointed` shows where in the command it is.
        Err(why) => Break(Err(CommandError {
            input: Some(GUIDE.to_owned()),
            ..err("arguments.item.component.malformed", &[&GUIDE, &why])
        })),
    }
}
