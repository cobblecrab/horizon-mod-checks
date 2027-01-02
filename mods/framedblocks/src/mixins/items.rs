fn items(game: &Game<'_>, stack: &ItemStack, display: DisplayContext, owner: Option<&OwnerState>, seed: i32, hand: CitHand) -> ::core::ops::ControlFlow<ItemRenderState> {
    use crate::game::item_draw::fnr_framedblocks_items as ours;
    let Some(state) = ours::once(|| game.resolve_item_uncached_into(stack, display, owner, seed, hand, Vec::new())) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    ::core::ops::ControlFlow::Break(ours::add(state, display == DisplayContext::Gui))
}
