// The same rules as the server's, but for the output, which only the server makes.
fn predicting(
    menu: &mut horizon_client::menu::Menu,
    env: &horizon_client::menu::Env,
    clicks: &[(i16, i32, Input)],
) -> ::core::ops::ControlFlow<Option<(Vec<Predicted>, bool)>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    if menu.registry_id() != Some(::mod_transmog::MENU) {
        return Continue(());
    }
    let Some(mut fuel) = ::mod_transmog::open::predicted() else {
        return Continue(());
    };
    let thrown = menu.dropped.len();
    let mut predicted = Vec::with_capacity(clicks.len());
    for &(slot, button, input) in clicks {
        let before = menu_items(menu);
        let at = i32::from(slot);
        if !crate::game::lan_crafting::fnr_transmog_menu::click(menu, env, at, button, input, &mut fuel, false) {
            return Break(None);
        }
        let changed = changed_slots(&before, menu);
        predicted.push((slot, button, input, changed, menu.carried.clone()));
    }
    ::mod_transmog::open::predict(Some(fuel));
    Break(Some((predicted, menu.dropped.len() > thrown)))
}
