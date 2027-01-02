fn hotbar_icon(stack: &ItemStack) -> ::core::ops::ControlFlow<bool> {
    if crate::game::native_hooks::fnr_transmog_looks::changes(stack) {
        return ::core::ops::ControlFlow::Break(false);
    }
    ::core::ops::ControlFlow::Continue(())
}
