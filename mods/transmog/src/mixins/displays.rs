// An item display shows what its item looks like: `ItemDisplayRenderer` asks for the model in the same place as everything
// else. Horizon keeps the models of plain items ready and takes those before it asks anywhere.
fn displays(
    game: &mut Game<'_>,
    camera: glam::DVec3,
    partial: f64,
    out: &mut Vec<Vertex>,
) -> ::core::ops::ControlFlow<()> {
    use crate::game::native_hooks::fnr_transmog_looks::shown_in_slot;
    use ::core::ops::ControlFlow::{Break, Continue};
    let looks: Vec<_> =
        game.text_displays.iter().filter_map(|(id, display)| Some((*id, shown_in_slot(display.item.as_ref())?))).collect();
    if looks.is_empty() {
        return Continue(());
    }
    let Some(_again) = ::mod_transmog::looks::Again::start() else { return Continue(()) };
    let items: Vec<_> = looks
        .into_iter()
        .filter_map(|(id, look)| Some((id, ::core::mem::replace(&mut game.text_displays.get_mut(&id)?.item, look))))
        .collect();
    let drawn = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
        game.block_item_display_geometry(camera, partial, out)
    }));
    for (id, item) in items {
        if let Some(display) = game.text_displays.get_mut(&id) {
            display.item = item;
        }
    }
    if let Err(trouble) = drawn {
        ::std::panic::resume_unwind(trouble);
    }
    Break(())
}
