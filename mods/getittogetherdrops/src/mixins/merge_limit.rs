fn merge_limit(game: &Game<'_>, stack: &ItemStack) -> ::core::ops::ControlFlow<u32> {
    let tags = &game.items().item_tags;
    let rule = ::mod_getittogetherdrops::rule(|tag| {
        tags.get(tag).is_some_and(|items| items.contains(&*stack.item))
    });
    let settings = ::mod_getittogetherdrops::settings::get();
    if ::mod_getittogetherdrops::replaces_vanilla(rule, settings) {
        return ::core::ops::ControlFlow::Break(stack.count);
    }
    ::core::ops::ControlFlow::Continue(())
}
