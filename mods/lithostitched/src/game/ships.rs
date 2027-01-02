// The original's shipwrecks (`fnr_litho_ships`). It has a copy of each of the game's 20 with only its first look, oak and
// spruce, so that its lists of woods have one thing to begin with. They are made here out of the game's own files.
use ::horizon_assets::resource_source::Resource;
use ::horizon_core::nbt::{Compound, JavaString, Limits, NamedTag, Tag, write_named};
use ::horizon_world::compression::Compression;
use ::horizon_world::worldgen::overrides::WorldgenOverrides;
use ::horizon_world::worldgen::structure::template_file::TemplateFile;
use ::mod_lithostitched::ships::{Cell, Ship as Cells, join};
use ::std::collections::BTreeMap;
use ::std::path::Path;

const SHIPS: [&str; 20] = [
    "rightsideup_backhalf",
    "rightsideup_backhalf_degraded",
    "rightsideup_fronthalf",
    "rightsideup_fronthalf_degraded",
    "rightsideup_full",
    "rightsideup_full_degraded",
    "sideways_backhalf",
    "sideways_backhalf_degraded",
    "sideways_fronthalf",
    "sideways_fronthalf_degraded",
    "sideways_full",
    "sideways_full_degraded",
    "upsidedown_backhalf",
    "upsidedown_backhalf_degraded",
    "upsidedown_fronthalf",
    "upsidedown_fronthalf_degraded",
    "upsidedown_full",
    "upsidedown_full_degraded",
    "with_mast",
    "with_mast_degraded",
];

/// The original's version of a ship. `None` for one that isn't the game's own any more.
fn plain(mut ship: Tag) -> Option<Tag> {
    let Tag::Compound(root) = &mut ship else { return None };
    let Some(Tag::List(looks)) = root.remove(&JavaString::from("palettes")) else { return None };
    let Some(Tag::List(mut look)) = looks.into_iter().next() else { return None };
    let Some(Tag::List(size)) = root.get(&JavaString::from("size")) else { return None };
    let whole = |tag: &Tag| if let Tag::Int(number) = tag { *number } else { 0 };
    let [wide, high, deep] = [0, 1, 2].map(|n| size.get(n).map_or(0, whole));
    let Some(Tag::List(blocks)) = root.get_mut(&JavaString::from("blocks")) else { return None };
    let place = |block: &Tag| match block.get("pos") {
        Some(Tag::List(place)) => Some([0, 1, 2].map(|n| place.get(n).map_or(0, whole))),
        _ => None,
    };
    let looks: Vec<Cell> = look.iter().map(cell).collect();
    let state = |block: &Tag| looks.get(usize::try_from(block.get("state").map_or(0, whole)).ok()?).cloned();
    let mut cells: Cells = blocks.iter().filter_map(|block| Some((place(block)?, state(block)?))).collect();
    join(&mut cells);
    // The copies were made by placing the ships in an empty world and saving them, with the air around them.
    let mut numbers: BTreeMap<Cell, i32> = BTreeMap::new();
    look.clear();
    let mut number = |cell: Cell| {
        let next = numbers.len() as i32;
        let number = *numbers.entry(cell.clone()).or_insert(next);
        if number == next {
            look.push(written(cell));
        }
        Tag::Int(number)
    };
    for block in blocks.iter_mut() {
        if let Some(cell) = place(block).and_then(|at| cells.get(&at))
            && let Tag::Compound(block) = block
        {
            block.insert("state".into(), number(cell.clone()));
        }
    }
    let air = number(Cell { name: "minecraft:air".into(), properties: BTreeMap::new() });
    for y in 0..high {
        for x in 0..wide {
            for z in 0..deep {
                if !cells.contains_key(&[x, y, z]) {
                    let place = Tag::List(vec![Tag::Int(x), Tag::Int(y), Tag::Int(z)]);
                    blocks.push(Tag::compound([("pos", place), ("state", air.clone())]));
                }
            }
        }
    }
    root.insert("palette".into(), Tag::List(look));
    Some(ship)
}

/// A block as a building's file has it.
fn cell(tag: &Tag) -> Cell {
    let text = |tag: &Tag| if let Tag::String(text) = tag { text.to_string_lossy().to_string() } else { String::new() };
    let properties = match tag.get("properties").or_else(|| tag.get("Properties")) {
        Some(Tag::Compound(all)) => all.iter().map(|(name, value)| (name.to_string_lossy().to_string(), text(value))).collect(),
        _ => BTreeMap::new(),
    };
    Cell { name: tag.get("id").or_else(|| tag.get("Name")).map(text).unwrap_or_default(), properties }
}

fn written(cell: Cell) -> Tag {
    let mut all = Compound::new();
    all.insert("id".into(), Tag::String(cell.name.as_str().into()));
    if !cell.properties.is_empty() {
        let text = |(name, value): (String, String)| (name.as_str().into(), Tag::String(value.as_str().into()));
        all.insert("properties".into(), Tag::Compound(cell.properties.into_iter().map(text).collect()));
    }
    Tag::Compound(all)
}

fn is_ship(id: &str) -> bool {
    id.strip_prefix("minecraft:").unwrap_or(id).strip_prefix("shipwreck/").is_some_and(|name| SHIPS.contains(&name))
}

/// Gives a world the original's ships, except those that a pack has its own of.
pub fn add(dir: &Path, world: &mut WorldgenOverrides) {
    for name in SHIPS {
        let id = format!("minecraft:shipwreck/{name}");
        if world.templates().contains_key(&id) {
            continue;
        }
        let read = || {
            let file = TemplateFile::read(&dir.join(format!("structure/minecraft/shipwreck/{name}.nbt"))).ok()?;
            let ship = NamedTag { name: "".into(), tag: plain(file.tag().ok()?)? };
            Compression::Gzip.encode(&write_named(&ship, Limits::templates()).ok()?).ok()
        };
        match read() {
            Some(bytes) => world.set_template(id, Resource::bytes(bytes)),
            None => ::log::warn!("Lithostitched: can't read {id}"),
        }
    }
}

/// What `/place template` and structure blocks read.
pub fn read(id: &str, file: Option<Tag>) -> Option<Tag> {
    if !is_ship(id) || !::mod_lithostitched::settings::now().breaks_seed_parity {
        return file;
    }
    // A pack's own has other looks than the game's eight.
    let ours = |file: &Tag| matches!(file.get("palettes"), Some(Tag::List(looks)) if looks.len() == 8);
    match file {
        Some(file) if ours(&file) => plain(file),
        file => file,
    }
}
