// The quads are drawn with those of moving blocks: see-through, sorted, and each corner with its own colour and light.
fn ghost(game: &Game<'_>, camera: DVec3, entities: &mut Vec<Vertex>) {
    crate::game::remote::fnr_framedblocks_ghost::cracks(game, camera, entities);
    let vertex = |sprite: u32, corner: &::mod_framedblocks::ghost::Corner| Vertex {
        pos: corner.pos,
        uv: corner.uv,
        layer: ::horizon_client::gfx::TERRAIN_MODEL_TRANSLUCENT_OVERLAY | sprite << 16,
        color: corner.color,
        light: corner.light,
        // No side, so no shade of its own: the colours have it.
        normal: [0; 4],
        glint_uv: [0.0; 2],
    };
    ::mod_framedblocks::ghost::take(|sprite, corners| entities.extend(corners.iter().map(|corner| vertex(sprite, corner))));
    // Drawn where the game draws see-through particles: after water, glass and the lines around a block. That takes the texture from the
    // game's one big picture.
    ::mod_framedblocks::ghost::take_picture(|sprite, name, corners| {
        let rect = name.and_then(|name| game.gui.atlas.sprites.get(name.strip_prefix("minecraft:").unwrap_or(name)));
        entities.extend(corners.iter().map(|corner| match rect {
            ::core::option::Option::Some(rect) => Vertex {
                uv: [rect.u0 + (rect.u1 - rect.u0) * corner.uv[0], rect.v0 + (rect.v1 - rect.v0) * corner.uv[1]],
                layer: ::horizon_client::gfx::TRANSLUCENT_PARTICLE_OVERLAY,
                ..vertex(sprite, corner)
            },
            ::core::option::Option::None => vertex(sprite, corner),
        }));
    });
    if let ::core::option::Option::Some((quads, color)) = ::mod_framedblocks::ghost::take_half() {
        // The line goes around whatever its texture fills, and the pass that draws it only knows the game's one big picture. The half is
        // of stone in the original, which has no holes: one dot of it does for every corner.
        let stone = game.gui.atlas.sprites.get("block/stone").map_or([0.0; 2], |rect| [(rect.u0 + rect.u1) / 2.0, (rect.v0 + rect.v1) / 2.0]);
        let corner = |corner| Vertex { uv: stone, layer: 0, ..vertex(0, corner) };
        let half: Vec<Vertex> = quads.iter().flat_map(|(_, corners)| corners.iter().map(corner)).collect();
        game.mark_outline(&half, color);
    }
}
