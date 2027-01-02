// Draws all shadows of this frame when a mob with another look is there, and then the game draws none. It's the game's own loop from
// `entity_geometry` with one line more, because nothing else there can be changed: compare them when Horizon changes.
// The shadows of the mobs come first, in their own order (`horizon_client::shadows::mob_casters`).
fn shadows(game: &Game<'_>, camera: glam::DVec3, alpha: f64, out: &mut Vec<Vertex>, by_the_pack: bool, shadows: bool) -> bool {
    if by_the_pack || !shadows {
        return shadows;
    }
    let Some(picture) = game.gui.atlas.sprites.get("misc/shadow").copied() else { return shadows };
    let Some(looks) = ::mod_geckolib::shadow::of(game.mobs.iter().filter(|m| !m.is_invisible()).map(|m| &*m.kind.id)) else { return shadows };
    let ambient = game.dimension_type().ambient_light;
    let darken = game.sky_darken();
    let view = game.view_frustum.as_ref().filter(|_| game.pack_ids.is_none() && game.native_shaders.picked.is_empty());
    let mut looks = looks.into_iter();
    for mut caster in game.entity_shadow_casters(alpha) {
        if let Some([radius, strength]) = looks.next().flatten() {
            (caster.radius, caster.strength) = (radius, strength);
        }
        if view.is_some_and(|view| !horizon_client::shadows::in_view(view, camera, &caster)) {
            continue;
        }
        let bounds = |state| game.res.collision().cached_shapes().cached_shape(state).ok().flatten().and_then(|shape| shape.bounds());
        horizon_client::shadows::shadow(&game.world, game.res.facts(), &bounds, picture, camera, &caster, ambient, darken, out);
    }
    false
}
