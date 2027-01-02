// Commands that look for an item by its guide, such as `/clear @s *[guideme:guide_id="a:b"]`: Horizon only knows a mod's own
// component where an item is made, and not where one is looked for.
fn named(game: &mut Game<'_>) -> ::core::ops::ControlFlow<()> {
    use ::core::ops::ControlFlow::{Break, Continue};
    const GUIDE: &str = "guideme:guide_id";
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
    if !known.iter().any(|id| id == GUIDE) {
        known.push(GUIDE.to_owned());
    }
    Break(())
}
