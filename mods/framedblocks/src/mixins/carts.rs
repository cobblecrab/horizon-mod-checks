fn carts(
    _gate: &mut horizon_world::move_gate::MoveGate,
    around: &mut horizon_client::collisions::EntityCollisions<'_, SceneCollisions<'_, '_>>,
    bounds: horizon_core::geometry::Aabb,
    movement: Vec3,
    _step: f32,
    on_ground: bool,
    _own: impl FnOnce(&mut horizon_world::move_gate::MoveGate, &mut horizon_client::collisions::EntityCollisions<'_, SceneCollisions<'_, '_>>, horizon_core::geometry::Aabb, Vec3, f32, bool) -> horizon_client::Result<Vec3>,
) -> horizon_client::Result<Vec3> {
    fnr_framedblocks_carts::moved(around, bounds, movement, on_ground)
}
