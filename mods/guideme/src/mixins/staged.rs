fn staged(game: &Game<'_>, batch: &mut HudBatch, start: usize, rect: [f32; 4]) -> ::core::ops::ControlFlow<()> {
    let Some(stage) = ::mod_guideme::engine::staged() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let (x, y) = ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0);
    let noise = game.gui.atlas.sprites.get("guideme:block/noise").copied();
    let white = horizon_client::gfx::lightning::white_uv(&game.gui.atlas.font.white());
    let on_noise = |[u, v]: [f32; 2]| {
        noise.map_or(white, |noise| [noise.u0 + u * (noise.u1 - noise.u0), noise.v0 + v * (noise.v1 - noise.v0)])
    };
    let paint = |batch: &mut HudBatch, faces: &[::mod_guideme::engine::Face], mark: bool| {
        for face in faces {
            let corners = face.corners.map(|corner| [corner[0] + x, corner[1] + y, corner[2]]);
            let uv = if mark { face.uv.map(on_noise) } else { face.uv };
            let first = batch.vertices.len();
            batch.quad_3d(corners, uv, face.colors[0]);
            // Two triangles, each with corners of its own: the shadow in a corner fades away over the face.
            for (vertex, corner) in batch.vertices[first..].iter_mut().zip([0, 1, 2, 0, 2, 3]) {
                vertex.color = face.colors[corner];
            }
        }
        batch.vertices.len()
    };
    let start = if stage.stars.is_empty() {
        start
    } else {
        // Horizon can draw the starry night, but not behind other blocks. So it comes first, with an almost clear sheet at
        // the same place that hides what is behind it from everything that comes after.
        let others = batch.vertices.split_off(start);
        let place = |face: &::mod_guideme::engine::Face| face.corners.map(|corner| [corner[0] + x, corner[1] + y, corner[2]]);
        for face in &stage.stars {
            // Without a depth: outside the scene's own pass only 0 to 1 is drawn.
            batch.quad_3d(place(face).map(|[x, y, _]| [x, y, 0.0]), [white; 4], u32::MAX);
        }
        batch.blend_since(start, horizon_client::hud::Blend::EndPortal);
        batch.clip_since(start, rect[0], rect[1], rect[2], rect[3]);
        let sprite = |name: &str| {
            let sprite = game.gui.atlas.sprites.get(name);
            sprite.map_or([0.0; 4], |at| [at.u0, at.v0, at.u1 - at.u0, at.v1 - at.v0])
        };
        batch.end_portal = horizon_client::hud::EndPortalFill {
            sprites: [sprite("environment/end_sky"), sprite("entity/end_portal/end_portal")],
            game_time: horizon_client::gfx::shader_game_time((stage.now / 50) as i64, (stage.now % 50) as f32 / 50.0),
        };
        let start = batch.vertices.len();
        for face in &stage.stars {
            batch.quad_3d(place(face), [white; 4], 0x0232_280A);
        }
        batch.vertices.extend(others);
        start
    };
    let mut start = start;
    let mut blocks = paint(batch, &stage.faces, false);
    if !stage.shine.is_empty() {
        let moved = game.glint().map_or([0.0; 2], |glint| glint.uv([0.0; 2]));
        let frame = game.glint_frame;
        let armor = horizon_client::item_render::Glint { speed: frame.speed, alpha: frame.alpha, millis: frame.millis, scale: 0.16 };
        for face in &stage.shine {
            let corners = face.corners.map(|corner| [corner[0] + x, corner[1] + y, corner[2]]);
            let Some(shine) = face.shine else {
                // Its own picture, added to what is behind it as light: what is drawn like a shine is always added.
                batch.quad_3d(corners, face.uv, face.colors[0]);
                continue;
            };
            let places = shine.places.map(|place| match shine.armor {
                true => armor.uv(place),
                false => [place[0] + moved[0], place[1] + moved[1]],
            });
            batch.quad_3d_glint(corners, face.uv, places, shine.armor);
        }
        batch.depth_glint_since(start, blocks, rect);
        (start, blocks) = (batch.vertices.len(), batch.vertices.len());
        if !stage.behind.is_empty() || !stage.marks.is_empty() {
            // The marks have to know what is before them, and that was forgotten with the shine. So the blocks come once
            // more, almost clear.
            blocks = paint(batch, &stage.faces, false);
            for vertex in &mut batch.vertices[start..] {
                vertex.color = vertex.color & 0x00FF_FFFF | 0x0200_0000;
            }
        }
    }
    let behind = paint(batch, &stage.behind, true);
    let marks = paint(batch, &stage.marks, true);
    let runs = [(behind, OverlayDepth::ThroughWalls), (marks, OverlayDepth::Tested)];
    if start < marks {
        batch.depth_overlays_since(start, blocks, rect, runs);
    }
    if !stage.on_top.is_empty() {
        let start = batch.vertices.len();
        paint(batch, &stage.on_top, true);
        batch.depth_since(start, rect);
    }
    ::core::ops::ControlFlow::Break(())
}
