//! The picture maker for resource packs: an entry `{ "type": "allthecompressed:stacking", "base": …, "overlay": …,
//! "sprite": … }` in an atlas file lays one picture over another. The mod's own pictures don't use it.
use mod_api::Tag;
use mod_api::{Identifier, ResourceReader, SpriteSourceOutput};
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;

pub const SOURCE: &str = "allthecompressed:stacking";

/// A picture: how wide and high, and its red, green, blue and alpha.
struct Picture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn file(texture: &Identifier) -> String {
    format!("{}:textures/{}.png", texture.namespace(), texture.path())
}

fn read(resources: &dyn ResourceReader, name: &str) -> Option<Vec<u8>> {
    resources.read(&Identifier::parse(name).ok()?)
}

fn picture(bytes: &[u8]) -> Result<Picture, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut pixels).map_err(|error| error.to_string())?;
    pixels.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => pixels,
        png::ColorType::GrayscaleAlpha => {
            pixels.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()
        }
        other => return Err(format!("unexpected colours {other:?}")),
    };
    Ok(Picture { width: info.width, height: info.height, rgba })
}

/// What the `.mcmeta` beside a picture says. Nothing when there is none, and an error when it can't be read.
fn about(resources: &dyn ResourceReader, file: &str) -> Result<Value, String> {
    match read(resources, &format!("{file}.mcmeta")) {
        None => Ok(Value::Null),
        Some(text) => match serde_json::from_slice(&text) {
            Ok(about @ Value::Object(_)) => Ok(about),
            Ok(_) => Err(format!("{file}.mcmeta isn't an object")),
            Err(error) => Err(format!("{file}.mcmeta: {error}")),
        },
    }
}

/// The part that says how a picture gets smaller far away and where see-through begins (`TextureMetadataSection`).
fn texture(about: &Value) -> Result<Option<Value>, String> {
    let Some(texture) = about.get("texture") else {
        return Ok(None);
    };
    let known = ["auto", "mean", "cutout", "strict_cutout", "dark_cutout"];
    let right = texture.as_object().is_some_and(|texture| {
        texture.iter().all(|(key, value)| match key.as_str() {
            "blur" | "clamp" => value.is_boolean(),
            "mipmap_strategy" => value.as_str().is_some_and(|value| known.contains(&value)),
            "alpha_cutoff_bias" => value.is_number(),
            _ => true,
        })
    });
    if right { Ok(Some(texture.clone())) } else { Err(format!("Not a valid texture section: {texture}")) }
}

/// One pixel over another, with the game's own rounding (`ARGB.alphaBlend`).
fn over(below: [u8; 4], above: [u8; 4]) -> [u8; 4] {
    let (under, on) = (u32::from(below[3]), u32::from(above[3]));
    if on == 0 {
        return below;
    }
    if on == 255 || under == 0 {
        return above;
    }
    let alpha = on + under * (255 - on) / 255;
    let mix = |i: usize| (u32::from(above[i]) * on + u32::from(below[i]) * (alpha - on)) / alpha;
    [mix(0), mix(1), mix(2), alpha].map(|value| value.min(255) as u8)
}

/// The two pictures as one, and the base's part about textures.
fn stack(
    resources: &dyn ResourceReader,
    files: [(&str, Vec<u8>); 2],
) -> Result<(Picture, Option<Value>), String> {
    let [below, above] = [about(resources, files[0].0)?, about(resources, files[1].0)?];
    for (about, what) in [(&below, "Base"), (&above, "Overlay")] {
        if about.get("animation").is_some() {
            return Err(format!("{what} texture may not be animated"));
        }
    }
    let [mut base, overlay] = [picture(&files[0].1)?, picture(&files[1].1)?];
    if (base.width, base.height) != (overlay.width, overlay.height) {
        return Err("Input textures have mismatched sizes".into());
    }
    for (below, above) in base.rgba.as_chunks_mut::<4>().0.iter_mut().zip(overlay.rgba.as_chunks::<4>().0) {
        *below = over(*below, *above);
    }
    Ok((base, texture(&below)?))
}

/// A picture made here and what the game has to know about it: the sprite, its size, its pixels as one number, and the text for
/// a `.mcmeta`.
type Kept = (Identifier, (u32, u32), u64, String);

/// `SpriteSourceOutput::Pixels` has no place for the base's part about textures. It waits here until the game puts the picture
/// among its files: the mixin `beside` lays it down there.
static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

fn number(rgba: &[u8]) -> u64 {
    let mut number = DefaultHasher::new();
    rgba.hash(&mut number);
    number.finish()
}

fn keep(sprite: &Identifier, made: &Picture, texture: Option<Value>) {
    let mut kept = KEPT.lock().unwrap_or_else(|broken| broken.into_inner());
    let size = (made.width, made.height);
    // Without one there is nothing to look for, so nearly every game never makes the number.
    if texture.is_none() && !kept.iter().any(|(other, ..)| other == sprite) {
        return;
    }
    let pixels = number(&made.rgba);
    kept.retain(|(other, was, before, _)| (other, *was, *before) != (sprite, size, pixels));
    if let Some(texture) = texture {
        kept.push((sprite.clone(), size, pixels, serde_json::json!({ "texture": texture }).to_string()));
    }
}

/// The `.mcmeta` for a picture that the game lays down as the file `path`, if one was made here with something to say.
pub fn beside(path: &str, (width, height, rgba): (u32, u32, &[u8])) -> Option<String> {
    let kept = KEPT.lock().unwrap_or_else(|broken| broken.into_inner());
    let named = |sprite: &Identifier| path.ends_with(&format!("/{}.png", sprite.path()));
    if !kept.iter().any(|(sprite, size, ..)| *size == (width, height) && named(sprite)) {
        return None;
    }
    let pixels = number(rgba);
    let found = kept.iter().find(|(sprite, size, was, _)| {
        *size == (width, height) && *was == pixels && named(sprite)
    });
    found.map(|(.., text)| text.clone())
}

/// Why an entry adds nothing, as loud as the original says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    Warning(String),
    Error(String),
}

/// What went wrong and isn't in the log yet. A mod has no log of its own: the mixin `said` writes these.
static UNSAID: Mutex<Vec<Trouble>> = Mutex::new(Vec::new());

pub fn say(trouble: Trouble) {
    UNSAID.lock().unwrap_or_else(|broken| broken.into_inner()).push(trouble);
}
pub fn unsaid() -> Vec<Trouble> {
    std::mem::take(&mut UNSAID.lock().unwrap_or_else(|broken| broken.into_inner()))
}

/// What one entry adds to the atlas, or why it adds nothing.
pub fn sprite(config: &Tag, resources: &dyn ResourceReader) -> Result<SpriteSourceOutput, Trouble> {
    let field = |name: &str| match config.get(name) {
        Some(Tag::String(text)) => {
            let text = text.to_string_lossy();
            Identifier::parse(&text).map_err(|_| Trouble::Error(format!("Not a valid id: {text}")))
        }
        _ => Err(Trouble::Error(format!("No key {name}"))),
    };
    let (base, overlay, sprite) = (file(&field("base")?), file(&field("overlay")?), field("sprite")?);
    let below = read(resources, &base)
        .ok_or_else(|| Trouble::Warning(format!("Missing base source texture: {base}")))?;
    let above = read(resources, &overlay)
        .ok_or_else(|| Trouble::Warning(format!("Missing overlay source texture: {overlay}")))?;
    let made = stack(resources, [(&base, below), (&overlay, above)]);
    let made = made
        .map_err(|error| Trouble::Error(format!("Failed to create stacked texture '{sprite}': {error}")))?;
    let (made, texture) = made;
    keep(&sprite, &made, texture);
    Ok(SpriteSourceOutput::Pixels { sprite, width: made.width, height: made.height, rgba: made.rgba })
}
