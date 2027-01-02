// Gives the game's big picture what GeckoLib needs: `crate::game::client_reload::fnr_geckolib_pictures`. See `sprites` in
// `src/faces.rs`.
use ::horizon_assets::resource_source::{Resource, ResourceRoot};
use ::mod_geckolib::faces::{ADDED, PLAIN, SOLID, solid};
use ::mod_geckolib::resources::MODELS_FOLDER;
use ::std::collections::BTreeMap;

/// The folders of `textures/` that the game takes anyway for every mod.
const TAKEN: [&str; 4] = ["entity/", "mob_effect/", "particle/", "painting/"];

pub fn add(root: ResourceRoot) -> ResourceRoot {
    let source = root.source().clone();
    let mut files = BTreeMap::new();
    for namespace in source.namespaces("assets") {
        let models = format!("assets/{namespace}/{MODELS_FOLDER}/");
        if namespace == "minecraft" || source.list(&models).is_empty() {
            continue;
        }
        let textures = format!("assets/{namespace}/textures/");
        for file in source.list(&textures) {
            let Some(name) = file.strip_prefix(&*textures) else { continue };
            // Pictures for windows aren't on models, and are large.
            if !name.ends_with(".png") || name.starts_with("gui/") || name.starts_with(ADDED) {
                continue;
            }
            let Ok(png) = source.read(&file) else { continue };
            let mut put = |kind: &str, png: Resource| {
                let to = format!("{textures}{ADDED}/{kind}/{name}");
                let how = format!("{file}.mcmeta");
                if source.contains(&how) {
                    files.insert(format!("{to}.mcmeta"), Resource::file(source.clone(), how));
                }
                files.insert(to, png);
            };
            let decoded = ::horizon_client::hud::decode_bytes(&png);
            if let Ok((width, height, mut rgba)) = decoded
                && solid(&mut rgba).is_some()
                && let Some(png) = encode(width, height, &rgba)
            {
                put(SOLID, Resource::bytes(png));
            }
            if !TAKEN.iter().any(|folder| name.starts_with(folder)) {
                put(PLAIN, Resource::file(source.clone(), file.clone()));
            }
        }
    }
    let blocks = root.runtime_block_sprites().to_vec();
    root.with_runtime_textures(files, blocks)
}

fn encode(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut png, width, height);
    encoder.set_color(::png::ColorType::Rgba);
    encoder.set_depth(::png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(png)
}

/// Runs the game's own function, which this change is in front of. `None` when that is what's running now.
pub fn once(original: impl FnOnce() -> ResourceRoot) -> Option<ResourceRoot> {
    ::std::thread_local!(static INSIDE: ::core::cell::Cell<bool> = const { ::core::cell::Cell::new(false) });
    if INSIDE.replace(true) {
        return None;
    }
    let root = original();
    INSIDE.set(false);
    Some(root)
}
