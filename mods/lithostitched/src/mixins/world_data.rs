// What land is made from, with everything this mod changes about it.
fn world_data(
    dir: &::std::path::Path,
    overrides: &::horizon_world::worldgen::overrides::WorldgenOverrides,
    registry: &'static BlockRegistry,
) -> ::core::ops::ControlFlow<crate::Result<Arc<GeneratorData>>> {
    type Kept = ::std::sync::Mutex<
        ::std::vec::Vec<(::std::path::PathBuf, ::horizon_world::worldgen::overrides::WorldgenOverrides, Arc<GeneratorData>)>,
    >;
    type Answers = fn(
        &::std::path::Path,
        &::horizon_world::worldgen::overrides::WorldgenOverrides,
        &'static BlockRegistry,
        &Kept,
    ) -> ::core::option::Option<crate::Result<Arc<GeneratorData>>>;
    let answers = ::mod_lithostitched::door::answers::<Answers>();
    match answers.and_then(|answers| answers(dir, overrides, registry, &SHARED_DATA)) {
        ::core::option::Option::Some(data) => ::core::ops::ControlFlow::Break(data),
        ::core::option::Option::None => ::core::ops::ControlFlow::Continue(()),
    }
}
