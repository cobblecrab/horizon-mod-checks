//! What follows from a frame's shape: which sides hold something up or let a fence join, what redstone goes through, how mobs see it.
//!
//! Horizon takes all that from the block a mod's block is made like, whatever shape the mod gives it: a torch would stand on the
//! side of a slope, a fence would join a slab, and mobs would take a torch for a wall. It keeps it in tables it makes once for each
//! set of mods, and no mod is asked about it. So right after they're made, the rows of our own blocks are put right in them, from
//! what the running original answered. The idea is from Macaw's mods (`mods/mcwdoors/src/shapes.rs`).
use crate::tables::{Block, Ground, State, tables};
use std::collections::BTreeMap;

/// The rows of the list `"states"` of a JSON document, each without the comma behind it.
fn rows(text: &[u8]) -> Option<Vec<std::ops::Range<usize>>> {
    let (mut depth, mut at) = (0, 0);
    let mut key = false;
    let mut inside = false;
    let mut start = 0;
    let mut rows = Vec::new();
    while at < text.len() {
        match text[at] {
            b'"' => {
                let from = at + 1;
                at = from;
                while *text.get(at)? != b'"' {
                    at += if text[at] == b'\\' { 2 } else { 1 };
                }
                key = depth == 1 && text.get(from..at)? == b"states";
            }
            open @ (b'[' | b'{') => {
                depth += 1;
                inside |= depth == 2 && key && open == b'[';
                if inside && depth == 3 {
                    start = at;
                }
            }
            b']' | b'}' => {
                if inside && depth == 3 {
                    rows.push(start..at + 1);
                }
                depth -= 1;
                if inside && depth == 1 {
                    return Some(rows);
                }
            }
            b':' | b' ' | b'\n' | b'\r' | b'\t' => {}
            _ => key = false,
        }
        at += 1;
    }
    None
}

/// Which of the mod's blocks a row of `facts.json` is about, and its state in the original.
fn read(row: &str) -> Option<(&'static Block, State)> {
    let id = row.strip_prefix("[\"")?.split('"').next()?;
    let block = id.starts_with("framedblocks:").then(|| tables().block(id))??;
    let properties = row.split_once("\"properties\":{").map_or("", |(_, rest)| rest.split('}').next().unwrap_or(""));
    let words: Vec<_> = properties.split('"').skip(1).step_by(2).collect();
    Some((block, block.state(|name| words.as_chunks::<2>().0.iter().find(|pair| pair[0] == name).map(|pair| pair[1]))))
}

/// Horizon's list of the files it made, with their lengths.
pub const STAMP: &str = "horizon-mod-content.stamp";
/// Says in that list that the rows are right. The number goes up when they change.
pub const DONE: &str = "framedblocks-ground-3.txt";

/// The rows of `facts.json` that are about our blocks.
pub fn ours(facts: &str) -> Option<Vec<(usize, &'static Block, State)>> {
    Some(rows(facts.as_bytes())?.into_iter().enumerate().filter_map(|(at, row)| read(&facts[row]).map(|(block, own)| (at, block, own))).collect())
}

/// `table` with other rows for our blocks.
pub fn put_right(table: &str, ours: &[(usize, &'static Block, State)], mut row: impl FnMut(&str, &Block, State) -> Option<String>) -> Option<String> {
    let rows = rows(table.as_bytes())?;
    let mut all = String::with_capacity(table.len() + ours.len());
    let mut copied = 0;
    for (at, block, own) in ours {
        let old = rows.get(*at)?.clone();
        all.push_str(&table[copied..old.start]);
        all.push_str(&row(&table[old.clone()], block, *own)?);
        copied = old.end;
    }
    all.push_str(&table[copied..]);
    Some(all)
}

fn numbers(old: &str) -> Option<(u32, &str)> {
    let (first, rest) = old.split_once(',')?;
    Some((first.trim().parse().ok()?, rest))
}

const CONDUCTOR: u16 = 1 << 6;
const SOLID: u16 = 1 << 9;
const SOLID_RENDER: u16 = 1 << 10;
const SIGNAL: u16 = 1 << 11;

/// A row of `block-behaviours.json`: how steady it is, `state_flags` of `horizon_world::level::data`, and which fluid is in it.
pub fn behaviour(old: &str, steady: u32, ground: Ground, collision: &[[f32; 6]]) -> Option<String> {
    let (_, rest) = numbers(old.strip_prefix('[')?)?;
    let (was, rest) = numbers(rest)?;
    let solid = ground.flags & SOLID != 0;
    let mut flags = was & !0b110_1101;
    for (yes, flag) in [
        (solid, 1),
        (ground.flags & CONDUCTOR != 0, 1 << 2),
        (ground.flags & SIGNAL != 0, 1 << 3),
        (collision.is_empty(), 1 << 5),
        (solid && collision == [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]], 1 << 6),
    ] {
        if yes {
            flags |= flag;
        }
    }
    Some(format!("[{steady},{flags},{rest}"))
}

/// A row of `mob-data.json`: what a mob takes it for, the flags, and how high its top is.
pub fn mob(old: &str, ground: Ground, collision: &[[f32; 6]]) -> Option<String> {
    let rest: Vec<&str> = old.strip_suffix(']')?.splitn(4, ',').collect();
    let height = collision.iter().map(|one| one[4]).fold(0.0, f32::max);
    let more = rest.get(3).map(|rest| format!(",{rest}")).unwrap_or_default();
    (rest.len() >= 3).then(|| format!("[\"{}\",{},{height:?}{more}]", ground.path, ground.flags))
}

/// A row of `gameplay-facts.json`: how much light it stops, and whether its shape does so side by side.
pub fn light(old: &str, block: &Block, state: State) -> Option<String> {
    let mut row = old.to_owned();
    for (key, value) in [
        ("dampening", block.dampening(state).to_string()),
        ("skylight_down", block.skylight_passes(state).to_string()),
        ("shape_occlusion", block.uses_shape_for_light(state).to_string()),
        ("can_occlude", block.can_occlude().to_string()),
        ("solid_render", (block.ground(state).flags & SOLID_RENDER != 0).to_string()),
    ] {
        let key = format!("\"{key}\":");
        let at = row.find(&key)? + key.len();
        let end = at + row[at..].find([',', '}'])?;
        row.replace_range(at..end, &value);
    }
    Some(row)
}

/// The list `STAMP` with the new lengths, and with `DONE`. Its last line counts the files.
pub fn stamped(stamp: &str, mut lengths: BTreeMap<&str, usize>) -> String {
    let mut lines = stamp.lines();
    let mut all = vec![lines.next().unwrap_or_default().to_owned()];
    for line in lines.filter(|line| !line.starts_with("end ")) {
        let new = line.split_once(' ').and_then(|(_, name)| lengths.remove(name).map(|length| format!("{length} {name}")));
        all.push(new.unwrap_or_else(|| line.to_owned()));
    }
    // A file it doesn't list isn't checked, so it needs no line; ours does.
    all.extend(lengths.remove(DONE).map(|length| format!("{length} {DONE}")));
    all.push(format!("end {}\n", all.len() - 1));
    all.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACTS: &str = r#"{"other":[[1]],"states":[["minecraft:stone",false,{"id":"minecraft:stone"}],["framedblocks:framed_slab",false,"Block{framedblocks:framed_slab}",{"id":"framedblocks:framed_slab","properties":{"copycat_style":"false","top":"true","waterlogged":"false"}}]]}"#;

    #[test]
    fn only_our_own_rows_change() {
        let ours = ours(FACTS).expect("rows");
        let [(1, block, own)] = ours[..] else { panic!("another row") };
        assert_eq!((block.id, block.get(own, "top")), ("framedblocks:framed_slab", Some("true")));
        let whole = |shape: u16| tables().shapes[usize::from(shape)].clone();
        let (ground, collision) = (block.ground(own), whole(block.collision(own)));
        let old = r#"{"blocks":[{"id":"states"}],"states":[[262143,5,2,8,false,"HARP"],[262143,1045,2,8,false,"BASS"]],"items":[]}"#;
        let new = put_right(old, &ours, |row, _, _| behaviour(row, 2, ground, &collision));
        let right = r#"{"blocks":[{"id":"states"}],"states":[[262143,5,2,8,false,"HARP"],[2,1041,2,8,false,"BASS"]],"items":[]}"#;
        assert_eq!(new.as_deref(), Some(right));
        assert_eq!(mob(r#"["BLOCKED",1912,1.0]"#, ground, &collision), Some(format!("[\"BLOCKED\",{},1.0]", ground.flags)));
        let old = r#"{"id":1,"dampening":0,"skylight_down":true,"shape_occlusion":true,"can_occlude":false,"solid_render":true,"a":2}"#;
        let right = r#"{"id":1,"dampening":1,"skylight_down":false,"shape_occlusion":false,"can_occlude":true,"solid_render":false,"a":2}"#;
        assert_eq!(light(old, block, own).as_deref(), Some(right));
        assert_eq!(put_right(r#"{"states":[]}"#, &ours, |_, _, _| None), None);
    }

    #[test]
    fn the_list_of_files_stays_right() {
        let list = "hash\n7 a.json\n9 b.json\nend 2\n";
        assert_eq!(stamped(list, BTreeMap::from([("a.json", 8), (DONE, 2)])), format!("hash\n8 a.json\n9 b.json\n2 {DONE}\nend 3\n"));
    }
}
