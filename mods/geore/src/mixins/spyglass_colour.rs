// Fills the screen with the colour of an ore's spyglass, before the vignette and the scope. The game makes its own list
// first: this asks it once more, and that second time stays out of the way.
fn spyglass_colour(
    game: &Game<'_>,
    partial: f32,
    size: [u32; 2],
    scale: f32,
    hand_projection: [f32; 16],
) -> ::core::ops::ControlFlow<Vec<ScreenQuad>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    use horizon_client::screen_effects::{Blend, ScreenVertex};
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() || game.ui.hide_gui || !game.camera_type.is_first_person() {
        return Continue(());
    }
    let Some(stack) = game.using.and_then(|(slot, _)| game.stack_in(slot)) else {
        return Continue(());
    };
    let Some(argb) = ::mod_geore::spyglass_colour(&stack.item) else {
        return Continue(());
    };
    let white = game.gui.atlas.white;
    let (u, v) = ((white.u0 + white.u1) / 2.0, (white.v0 + white.v1) / 2.0);
    let [a, r, g, b] = argb.to_be_bytes().map(|part| f32::from(part) / 255.0);
    let corners = [[-1.0f32, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
    let colour = ScreenQuad {
        vertices: corners.map(|[x, y]| ScreenVertex {
            pos: [x, y, 0.0, 1.0],
            uv: [0.0, 0.0],
            rect: [u, v, u, v],
            color: [r, g, b, a],
        }),
        blend: Blend::Alpha,
        sampling: 0,
        water: false,
    };
    ASKED.set(true);
    let mut quads = game.screen_quads(partial, size, scale, hand_projection);
    ASKED.set(false);
    // Water and fire over the eyes belong to the world, so they stay under it. What the game lays over the whole screen
    // after them starts at the top left corner.
    let first = quads.iter().position(|quad| quad.vertices[0].pos == [-1.0, 1.0, 0.0, 1.0]).unwrap_or(quads.len());
    quads.insert(first, colour);
    Break(quads)
}
