fn rolls_told(
    game: &Game<'_>,
    stack: &ItemStack,
    nested: bool,
    creative: bool,
    advanced: bool,
    mod_callbacks: bool,
) -> ::core::ops::ControlFlow<Vec<(horizon_client::text::Text, u32)>> {
    match crate::game::stations::packingtape_rolls::told(stack) {
        Some(roll) => ::core::ops::ControlFlow::Break(game.build_stack_tooltip_lines(&roll, nested, creative, advanced, mod_callbacks)),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
