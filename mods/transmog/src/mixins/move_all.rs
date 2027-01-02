// `AbstractContainerScreen.mouseReleased` with Shift held: everything like what was moved, out of the same place. What goes
// in and what comes out are two places here, which Horizon can't tell apart.
fn move_all(game: &mut Game<'_>, slot: usize, moved: &ItemStack) -> ::core::ops::ControlFlow<()> {
    use ::core::ops::ControlFlow::{Break, Continue};
    use ::mod_transmog::table::{BAG, OUTPUT};
    let Some((window, mut fuel)) = crate::game::native_hooks::fnr_transmog_screen::fuel(game) else {
        return Continue(());
    };
    if game.detached_menu().is_some() {
        return Break(());
    }
    let mut sent: Vec<Predicted> = Vec::new();
    game.menu_session(|menu, env, to_menu| {
        let place = |slot: usize| (slot >= OUTPUT) as u8 + (slot >= BAG) as u8;
        let clicked = place(to_menu(slot)?);
        for at in (0..menu.slot_count()).filter(|&at| place(at) == clicked) {
            let most = horizon_client::menu::item_max_stack(Some(env.loop_context), env.items, moved);
            let same = menu.slot(at).is_some_and(|it| it.same_item_same_components(moved) && it.count <= most);
            if !same || !menu.slot_gives(env, at) {
                continue;
            }
            let before = menu_items(menu);
            let input = Input::QuickMove;
            crate::game::lan_crafting::fnr_transmog_menu::click(menu, env, at as i32, 0, input, &mut fuel, false);
            sent.push((at as i16, 0, input, changed_slots(&before, menu), menu.carried.clone()));
        }
        Some(true)
    });
    ::mod_transmog::open::predict(Some(fuel));
    game.send_clicks(window, sent);
    Break(())
}
