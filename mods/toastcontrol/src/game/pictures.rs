// The see-through backgrounds, made when the game reads its pictures: `crate::game::client_reload::fnr_toastcontrol`. See `src/pictures.rs`.
use ::horizon_assets::resource_source::{Resource, ResourceRoot};
use ::mod_toastcontrol::pictures::{NAMES, path, translucent, vanilla};
use ::std::collections::BTreeMap;

pub fn add(root: ResourceRoot) -> ResourceRoot {
    let source = root.source().clone();
    // The original's don't change with a texture pack that has others for Minecraft's.
    let mut base = &source;
    while let Some(below) = base.underlay() {
        base = below;
    }
    let mut files = BTreeMap::new();
    for name in NAMES {
        let to = path(&format!("translucent/{name}"));
        // A texture pack may have one of its own.
        if source.contains(&to) {
            continue;
        }
        let read = base.read(&vanilla(name)).or_else(|_| source.read(&vanilla(name)));
        let Ok(Ok((width, height, rgba))) = read.map(|png| ::horizon_client::hud::decode_bytes(&png)) else { continue };
        let (height, rgba) = translucent(width as usize, height as usize, &rgba);
        if let Some(png) = encode(width, height as u32, &rgba) {
            files.insert(to, Resource::bytes(png));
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
