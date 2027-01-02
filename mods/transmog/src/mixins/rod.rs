fn rod(game: &Game<'_>) -> ::core::ops::ControlFlow<bool> {
    match crate::game::native_hooks::fnr_transmog_looks::seems_a_rod(game) {
        Some(rod) => ::core::ops::ControlFlow::Break(rod),
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
