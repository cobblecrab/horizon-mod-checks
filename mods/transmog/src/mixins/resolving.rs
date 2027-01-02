fn resolving(
    game: &Game<'_>,
    stack: &ItemStack,
    display: DisplayContext,
    owner: Option<&OwnerState>,
    seed: i32,
    hand: CitHand,
) -> ::core::ops::ControlFlow<ItemRenderState> {
    crate::game::native_hooks::fnr_transmog_looks::resolve(game, stack, owner, display, |look, owner| {
        game.resolve_item_in_hand(look, display, owner, seed, hand)
    })
}
