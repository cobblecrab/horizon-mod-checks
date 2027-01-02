// Commands that look for an item by its look, such as `/clear @s *[transmog:appearance_item]`: Horizon only knows a mod's own
// component where an item is made, and not where one is looked for.
fn named(game: &mut Game<'_>) -> ::core::ops::ControlFlow<()> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() {
        return Continue(());
    }
    ASKED.set(true);
    game.build_registries();
    ASKED.set(false);
    let known = &mut game.ui.registries.by_registry.entry("minecraft:data_component_type".into()).or_default().ids;
    if !known.iter().any(|id| id == ::mod_transmog::LOOK) {
        known.push(::mod_transmog::LOOK.to_owned());
    }
    Break(())
}
