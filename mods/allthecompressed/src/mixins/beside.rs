// As the function itself for a picture made of pixels, but one that the mod's picture maker made gets its `.mcmeta` beside it,
// with what the base's says about textures.
fn beside(
    origin: &SpriteOrigin,
    path: &str,
    files: &mut BTreeMap<String, Resource>,
) -> ::core::ops::ControlFlow<bool> {
    let SpriteOrigin::Pixels((width, height, rgba)) = origin else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Some(about) = ::mod_allthecompressed::stacking::beside(path, (*width, *height, rgba)) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Some(png) = encode((*width, *height, rgba.clone())) else {
        return ::core::ops::ControlFlow::Break(false);
    };
    files.insert([path, ".mcmeta"].concat(), Resource::bytes(about.into_bytes()));
    files.insert(path.to_owned(), Resource::bytes(png));
    ::core::ops::ControlFlow::Break(true)
}
