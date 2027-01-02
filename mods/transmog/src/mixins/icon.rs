fn icon(game: &Game<'_>, batch: &mut HudBatch, stack: &ItemStack, x: f32, y: f32) -> ::core::ops::ControlFlow<()> {
    crate::game::native_hooks::fnr_transmog_looks::icon(stack, |shown| game.draw_item_model(batch, shown, x, y))
}
