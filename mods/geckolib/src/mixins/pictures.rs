fn pictures(root: &ResourceRoot, sprites: &[RuntimeSprite]) -> ::core::ops::ControlFlow<ResourceRoot> {
    use crate::game::client_reload::fnr_geckolib_pictures as ours;
    let Some(root) = ours::once(|| super::runtime_sprites::stage_runtime_sprites(root.clone(), sprites)) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    ::core::ops::ControlFlow::Break(ours::add(root))
}
