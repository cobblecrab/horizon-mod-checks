// Puts right what follows from the shape of our blocks in the game's own tables: `crate::game::api_values::fnr_framedblocks_steady`.
// Why, and how: `src/steady.rs`.
use ::horizon_core::geometry::{Aabb, Direction, ShapeOp, Vec3, VoxelShape};
use ::horizon_world::block_support::SupportType;
use ::mod_framedblocks::steady;
use ::mod_framedblocks::tables::tables;
use ::std::collections::{BTreeMap, HashMap};
use ::std::path::Path;


/// The number the game keeps: a bit for each way of holding something, whole, middle or edge, and each side.
fn number(boxes: &[[f64; 6]]) -> Option<u32> {
    let mut shape = VoxelShape::empty();
    for [x, y, z, to_x, to_y, to_z] in boxes {
        let one = VoxelShape::from_box(Aabb::new(Vec3::new(*x, *y, *z), Vec3::new(*to_x, *to_y, *to_z))).ok()?;
        shape = shape.join(&one, ShapeOp::OR).ok()?;
    }
    let mut bits = 0;
    for (kind, support) in [SupportType::Full, SupportType::Center, SupportType::Rigid].into_iter().enumerate() {
        for side in Direction::ALL {
            if support.is_supporting(&shape, side).ok()? {
                bits |= 1 << (kind * 6 + side as usize);
            }
        }
    }
    Some(bits)
}

/// Another file in its place: the old one may be shared, and a stop halfway leaves it whole.
fn replace(root: &Path, name: &str, text: &str) -> ::std::io::Result<()> {
    let fresh = root.join(format!("{name}.framedblocks-{}", ::std::process::id()));
    ::std::fs::write(&fresh, text)?;
    ::std::fs::File::options().write(true).open(&fresh)?.sync_all()?;
    ::std::fs::rename(&fresh, root.join(name))
}

fn put_right(root: &Path, stamp: &str) -> ::std::io::Result<bool> {
    let Some(ours) = steady::ours(&::std::fs::read_to_string(root.join("facts.json"))?) else { return Ok(false) };
    let mut known: HashMap<Vec<[u64; 6]>, Option<u32>> = HashMap::new();
    let shape = |number: u16| &tables().shapes[usize::from(number)][..];
    let mut lengths = BTreeMap::new();
    for name in ["block-behaviours.json", "mob-data.json", "gameplay-facts.json"] {
        let old = ::std::fs::read_to_string(root.join(name))?;
        let new = steady::put_right(&old, &ours, |row, block, state| {
            let (ground, collision) = (block.ground(state), shape(block.collision(state)));
            match name {
                "block-behaviours.json" => {
                    let boxes = ::mod_framedblocks::blocks::support(block, state);
                    let key = boxes.iter().map(|one| one.map(f64::to_bits)).collect();
                    let sides = *known.entry(key).or_insert_with(|| number(&boxes));
                    steady::behaviour(row, sides?, ground, collision)
                }
                "mob-data.json" => steady::mob(row, ground, collision),
                _ => steady::light(row, block, state),
            }
        });
        let Some(new) = new else { return Ok(false) };
        replace(root, name, &new)?;
        lengths.insert(name, new.len());
    }
    replace(root, steady::DONE, "1\n")?;
    lengths.insert(steady::DONE, 2);
    replace(root, steady::STAMP, &steady::stamped(stamp, lengths))?;
    Ok(true)
}

pub(crate) fn made(root: &Path) {
    super::fnr_framedblocks_quick::at(root);
    // No list: Minecraft's own tables, without a mod's blocks.
    let Ok(stamp) = ::std::fs::read_to_string(root.join(steady::STAMP)) else { return };
    if stamp.contains(steady::DONE) {
        return;
    }
    match put_right(root, &stamp) {
        Ok(true) => {}
        Ok(false) => ::log::warn!("FramedBlocks-H: couldn't read the game's tables; torches, fences, redstone and mobs may take frames for whole blocks"),
        Err(error) => ::log::warn!("FramedBlocks-H: the game's tables: {error}"),
    }
}
