fn tooltip(
    game: &Game<'_>,
    stack: &ItemStack,
    nested: bool,
    creative: bool,
    advanced: bool,
    mod_callbacks: bool,
) -> ::core::ops::ControlFlow<Vec<(horizon_client::text::Text, u32)>> {
    if !nested && !horizon_client::item_tooltip::tooltip_display(stack).name_visible(creative) {
        return ::core::ops::ControlFlow::Continue(());
    }
    let make = crate::game::native_hooks::fnr_transmog_looks::Tooltip {
        advanced: advanced && !nested,
        colour: &|look| game.rarity_color(look),
        whole: &|look| game.build_stack_tooltip_lines(look, false, creative, advanced && !nested, mod_callbacks),
        warning: &|look, lines| game.push_op_warning(look, lines),
        same: &|| game.build_stack_tooltip_lines(stack, nested, creative, advanced, mod_callbacks),
    };
    crate::game::native_hooks::fnr_transmog_looks::tooltip(game, stack, &make)
}
