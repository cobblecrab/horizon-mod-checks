//! The two kinds of picture the original makes out of others while the game loads: `AreaMaskSource` (one part of a picture, moved to
//! another place) and `AnimationSplitterSource` (one frame of a picture that moves). `atlases/blocks.json` lists what is made with them,
//! and a resource pack can list more.
use mod_api::{Identifier, RegisterSpriteSourcesEvent, ResourceReader, SpriteSourceOutput, SpriteSourceReadEvent, Tag};
use serde_json::Value;

const MASK: &str = "framedblocks:area_mask";
const SPLITTER: &str = "framedblocks:anim_splitter";

pub fn know(event: &mut RegisterSpriteSourcesEvent<'_>) {
    event.sources.extend([SPLITTER, MASK].map(String::from));
}

struct Picture {
    wide: usize,
    high: usize,
    rgba: Vec<u8>,
}

impl Picture {
    fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
        let mut rgba = vec![0; reader.output_buffer_size().ok_or("it is too large")?];
        let info = reader.next_frame(&mut rgba).map_err(|error| error.to_string())?;
        rgba.truncate(info.buffer_size());
        if info.color_type == png::ColorType::GrayscaleAlpha {
            rgba = rgba.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect();
        }
        Ok(Self { wide: info.width as usize, high: info.height as usize, rgba })
    }

    fn dot(&self, x: usize, y: usize) -> [u8; 4] {
        let at = (y * self.wide + x) * 4;
        [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2], self.rgba[at + 3]]
    }

    /// The part of this size with its corner there.
    fn part(&self, [left, top]: [usize; 2], [wide, high]: [usize; 2]) -> Result<Self, String> {
        if wide == 0 || high == 0 || left + wide > self.wide || top + high > self.high {
            return Err(format!("no {wide} by {high} at {left}, {top} in {} by {}", self.wide, self.high));
        }
        let rgba = (0..wide * high).flat_map(|at| self.dot(left + at % wide, top + at / wide)).collect();
        Ok(Self { wide, high, rgba })
    }
}

/// How a picture moves: the `animation` of its `.mcmeta`.
struct Moves(Value);

impl Moves {
    fn number(&self, name: &str) -> Option<usize> {
        self.0.get(name)?.as_u64().map(|number| number as usize)
    }

    /// `AnimationMetadataSection.calculateFrameSize`.
    fn size(&self, picture: &Picture) -> [usize; 2] {
        let least = picture.wide.min(picture.high);
        match (self.number("width"), self.number("height")) {
            (None, None) => [least; 2],
            (wide, high) => [wide.unwrap_or(picture.wide), high.unwrap_or(picture.high)],
        }
    }

    /// The numbers of the frames it shows, if it says them.
    fn frames(&self) -> Option<Vec<usize>> {
        let number = |frame: &Value| frame.as_u64().or_else(|| frame.get("index")?.as_u64()).map(|number| number as usize);
        self.0.get("frames")?.as_array()?.iter().map(number).collect()
    }
}

/// A texture and how it moves.
fn texture(resources: &dyn ResourceReader, name: &str) -> Result<(Picture, Option<Moves>), String> {
    let id = Identifier::parse(name).map_err(|error| error.to_string())?;
    let file = |end: &str| Identifier::parse(&format!("{}:textures/{}.png{end}", id.namespace(), id.path())).ok();
    let read = |end: &str| file(end).and_then(|file| resources.read(&file));
    let picture = Picture::read(&read("").ok_or("it isn't there")?)?;
    let about = read(".mcmeta").and_then(|about| serde_json::from_slice::<Value>(&about).ok());
    Ok((picture, about.and_then(|about| about.get("animation").cloned()).map(Moves)))
}

fn number(entry: &Tag, name: &str) -> Option<i64> {
    Some(match entry.get(name)? {
        Tag::Byte(number) => i64::from(*number),
        Tag::Short(number) => i64::from(*number),
        Tag::Int(number) => i64::from(*number),
        Tag::Long(number) => *number,
        _ => return None,
    })
}

fn word(entry: &Tag, name: &str) -> Option<String> {
    match entry.get(name)? {
        Tag::String(word) => Some(word.to_string_lossy().to_string()),
        _ => None,
    }
}

/// A part of a picture and how far it is moved, in sixteenths: from where, how many, how far.
type Way = [usize; 3];

/// One direction of an entry, checked as `AreaMaskSource.CODEC` does.
fn way(entry: &Tag, [from, size, off]: [&str; 3]) -> Option<Way> {
    let (from, size) = (number(entry, from)?, number(entry, size)?);
    let off = if entry.get(off).is_some() { number(entry, off)? } else { 0 };
    let fits = (0..=15).contains(&from) && (1..=16).contains(&size) && from + size <= 16 && from + off >= 0 && from + size + off <= 16;
    fits.then_some([from as usize, size as usize, (from + off) as usize])
}

/// `AreaMaskInstance`: only that part of the picture, in its new place. In a finer picture the original leaves out the part's last dots:
/// it makes one less than the size larger, instead of the size.
fn masked(picture: &Picture, across: Way, down: Way) -> Picture {
    let mut made = Picture { wide: picture.wide, high: picture.high, rgba: vec![0; picture.rgba.len()] };
    let [finer_x, finer_y] = [picture.wide / 16, picture.high / 16];
    for y in 0..=(down[1] - 1) * finer_y {
        for x in 0..=(across[1] - 1) * finer_x {
            let to = ((down[2] * finer_y + y) * made.wide + across[2] * finer_x + x) * 4;
            made.rgba[to..to + 4].copy_from_slice(&picture.dot(across[0] * finer_x + x, down[0] * finer_y + y));
        }
    }
    made
}

fn mask(entry: &Tag, resources: &dyn ResourceReader) -> Result<Vec<(String, Picture)>, String> {
    let (from, sprite) = word(entry, "resource").zip(word(entry, "sprite")).ok_or("it needs `resource` and `sprite`")?;
    let sides = way(entry, ["x", "width", "offset_x"]).zip(way(entry, ["y", "height", "offset_y"]));
    let (across, down) = sides.ok_or("its part isn't inside the picture")?;
    let (picture, moves) = texture(resources, &from).map_err(|error| format!("{from}: {error}"))?;
    // GAP: Horizon takes no moving picture from a mod, so one that moves stands still at its first frame.
    let still = match moves {
        Some(moves) => frame(&picture, &moves, moves.frames().and_then(|all| all.first().copied()).unwrap_or(0))?,
        None => picture,
    };
    Ok(vec![(sprite, masked(&still, across, down))])
}

/// One frame, counted along the rows.
fn frame(picture: &Picture, moves: &Moves, at: usize) -> Result<Picture, String> {
    let size = moves.size(picture);
    let row = (picture.wide / size[0].max(1)).max(1);
    picture.part([at % row * size[0], at / row * size[1]], size)
}

fn split(entry: &Tag, resources: &dyn ResourceReader) -> Result<Vec<(String, Picture)>, String> {
    let from = word(entry, "resource").ok_or("it needs `resource`")?;
    let Some(Tag::List(frames)) = entry.get("frames") else { return Err("it needs `frames`".into()) };
    let (picture, moves) = texture(resources, &from).map_err(|error| format!("{from}: {error}"))?;
    let moves = moves.ok_or_else(|| format!("{from} doesn't move"))?;
    let one = |wanted: &Tag| {
        let (at, sprite) = number(wanted, "frame_idx").zip(word(wanted, "sprite")).ok_or("a frame needs `frame_idx` and `sprite`")?;
        let at = usize::try_from(at).map_err(|error| error.to_string())?;
        if moves.frames().is_some_and(|all| !all.contains(&at)) {
            return Err(format!("{from} has no frame {at}"));
        }
        Ok((sprite, frame(&picture, &moves, at)?))
    };
    frames.iter().map(one).collect()
}

pub fn make(event: &mut SpriteSourceReadEvent<'_>) {
    let made = match event.source {
        MASK => mask(event.config, event.resources),
        SPLITTER => split(event.config, event.resources),
        _ => return,
    };
    match made {
        Ok(made) => event.output.extend(made.into_iter().filter_map(|(sprite, picture)| {
            let sprite = Identifier::parse(&sprite).ok()?;
            Some(SpriteSourceOutput::Pixels { sprite, width: picture.wide as u32, height: picture.high as u32, rgba: picture.rgba })
        })),
        Err(error) => say!("[{}] a picture of {} can't be made: {error}", crate::ID, event.source),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every dot says where it is.
    fn numbered(wide: usize, high: usize) -> Picture {
        Picture { wide, high, rgba: (0..wide * high).flat_map(|at| [(at % wide) as u8, (at / wide) as u8, 0, 255]).collect() }
    }

    #[test]
    fn a_carpets_edge_is_the_last_row_of_its_wool() {
        let made = masked(&numbered(16, 16), [0, 16, 0], [15, 1, 0]);
        assert_eq!((made.dot(0, 0), made.dot(15, 0)), ([0, 15, 0, 255], [15, 15, 0, 255]));
        assert!(made.rgba[64..].iter().all(|byte| *byte == 0));
        // The original's own rounding: one row, without the last dot.
        let finer = masked(&numbered(32, 32), [0, 16, 0], [15, 1, 0]);
        assert_eq!((finer.dot(30, 0), finer.dot(31, 0), finer.dot(0, 1)), ([30, 30, 0, 255], [0; 4], [0; 4]));
    }

    #[test]
    fn a_frame_is_one_square_of_a_strip() {
        let strip = numbered(16, 48);
        let moves = Moves(serde_json::json!({"frames": [2, {"index": 1, "time": 3}]}));
        assert_eq!(moves.frames(), Some(vec![2, 1]));
        let made = frame(&strip, &moves, 2).unwrap();
        assert_eq!((made.wide, made.high, made.dot(3, 0)), (16, 16, [3, 32, 0, 255]));
        assert!(frame(&strip, &moves, 3).is_err());
    }
}
