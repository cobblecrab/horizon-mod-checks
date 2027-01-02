fn head_item(stack: ItemStack) -> ItemStack {
    crate::game::native_hooks::fnr_transmog_looks::instead(stack)
}
