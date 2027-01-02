fn held_item(stack: ItemStack) -> ItemStack {
    crate::game::native_hooks::fnr_transmog_looks::instead(stack)
}
