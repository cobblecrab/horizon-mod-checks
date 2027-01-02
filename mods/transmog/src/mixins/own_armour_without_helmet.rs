fn own_armour_without_helmet(
    game: crate::game::native_hooks::fnr_transmog_looks::Shared<'_>,
) -> ::core::ops::ControlFlow<Vec<(&Part, [f32; 4], u32, u32, bool)>> {
    match crate::game::native_hooks::fnr_transmog_looks::own_armour(game) {
        Some([_, chest, legs, feet]) => {
            ::core::ops::ControlFlow::Break(game.stack_armor_layers(&[None, chest, legs, feet]))
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
