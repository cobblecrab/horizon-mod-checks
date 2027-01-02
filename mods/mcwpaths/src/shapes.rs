// The same in each of Macaw's mods: change tools/macaw/shared, then run tools/macaw/generate.py.
//! What follows from a block's own shape.
//!
//! Horizon takes a new block's shape from its file, but what follows from the shape from the block it is made like: what stands on
//! it or hangs on it, whether redstone goes through, whether light goes past, whether mobs walk through it or appear on it. So a
//! path of one pixel counted as a whole stone. Horizon keeps all that in tables, which it writes once for each set of mods and
//! then only reads. This corrects the rows of this mod's blocks there, right after they are written: with it, nothing is asked
//! while the game runs.
//!
//! A door's own sound is in the same tables, so it goes along.
//!
//! What is right was asked of the running original, for every state (tools/macaw/Shapes.java).
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;

/// One state's answers in the original.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// `isFaceSturdy` for each `SupportType` and each side, a bit each.
    pub sturdy: u32,
    /// `isPathfindable`, `isValidSpawn`, `isRedstoneConductor`, `isSolid` and so on, as in Horizon's `mobs/data.rs`.
    pub flags: u16,
    /// `WalkNodeEvaluator.getPathTypeFromState`.
    pub path: &'static str,
    /// How high its top is, for what walks on it.
    pub height: f64,
}

const CONDUCTOR: u16 = 64;
const SOLID: u16 = 512;
/// The same in the table of blocks: `isSolid`, `isRedstoneConductor`, and whether nothing is in the way.
const IS_SOLID: u32 = 1;
const IS_CONDUCTOR: u32 = 1 << 2;
const IS_EMPTY: u32 = 1 << 5;

const STAMP: &str = "horizon-mod-content.stamp";

fn wrong(why: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

/// One state of a block, as Horizon's table of all states has it.
#[derive(serde::Deserialize)]
pub struct State {
    #[serde(rename = "id")]
    pub block: String,
    #[serde(default)]
    properties: BTreeMap<String, String>,
}

impl State {
    /// The value of a property, or nothing.
    pub fn says(&self, name: &str) -> &str {
        self.properties.get(name).map_or("", String::as_str)
    }
}

/// The rows of a list in one of Horizon's tables, each a piece of `text`.
fn rows<'a>(text: &'a str, list: &str) -> io::Result<Vec<&'a str>> {
    let table: BTreeMap<String, &RawValue> = serde_json::from_str(text)?;
    let rows = table.get(list).ok_or_else(|| wrong(format!("a table without {list}")))?;
    let rows: Vec<&RawValue> = serde_json::from_str(rows.get())?;
    Ok(rows.into_iter().map(RawValue::get).collect())
}

/// `text` with other rows in place of some of its own.
fn with(text: &str, new: &[(&str, String)]) -> String {
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for (old, new) in new {
        let start = old.as_ptr() as usize - text.as_ptr() as usize;
        out.push_str(&text[at..start]);
        out.push_str(new);
        at = start + old.len();
    }
    out.push_str(&text[at..]);
    out
}

fn behaviour(old: &str, row: Row) -> io::Result<String> {
    let mut values: Vec<serde_json::Value> = serde_json::from_str(old)?;
    let was = values.get(1).and_then(serde_json::Value::as_u64).ok_or_else(|| wrong("a row without flags"))? as u32;
    let mut flags = was & !(IS_SOLID | IS_CONDUCTOR | IS_EMPTY);
    for (yes, flag) in [(row.flags & SOLID != 0, IS_SOLID), (row.flags & CONDUCTOR != 0, IS_CONDUCTOR), (row.height == 0.0, IS_EMPTY)] {
        if yes {
            flags |= flag;
        }
    }
    values[0] = row.sturdy.into();
    values[1] = flags.into();
    Ok(serde_json::to_string(&values)?)
}

fn mob(old: &str, row: Row) -> io::Result<String> {
    let mut values: Vec<serde_json::Value> = serde_json::from_str(old)?;
    if values.len() < 3 {
        return Err(wrong("a row for mobs that is too short"));
    }
    values[0] = row.path.into();
    values[1] = row.flags.into();
    values[2] = row.height.into();
    Ok(serde_json::to_string(&values)?)
}

/// `BlockState.useShapeForLightOcclusion` is no for all of these, so light goes past them on every side.
fn light(old: &str, _: Row) -> io::Result<String> {
    let mut values: serde_json::Map<String, serde_json::Value> = serde_json::from_str(old)?;
    let occludes = values.get_mut("shape_occlusion").ok_or_else(|| wrong("a row without shape_occlusion"))?;
    *occludes = false.into();
    Ok(serde_json::to_string(&values)?)
}

/// The sound of a door that opens or closes. Horizon knows only that of the wood or metal it is made of.
fn sounds(old: &str, sound: impl Fn(&str) -> Option<&'static str>) -> io::Result<Option<String>> {
    let mut block: serde_json::Value = serde_json::from_str(old)?;
    let Some(sound) = block["name"].as_str().and_then(sound) else { return Ok(None) };
    let set = block.pointer_mut("/fields/type").and_then(|set| set.as_object_mut()).ok_or_else(|| wrong("a door without sounds"))?;
    set.insert("doorOpen".into(), sound.into());
    set.insert("doorClose".into(), sound.into());
    Ok(Some(serde_json::to_string(&block)?))
}

/// Writes a file as a whole or not at all: another game may be reading the old one.
fn replace(root: &Path, name: &str, text: &str) -> io::Result<()> {
    let beside = root.join(format!("{name}.{}.new", std::process::id()));
    let mut file = std::fs::File::create(&beside)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(beside, root.join(name))
}

/// Corrects the tables in `root`, once: `right` says what a state should have, and `sound` what a
/// door sounds like that has a sound of its own.
/// Horizon's list of finished files gets the new lengths, and `done`, a file that says it happened.
pub fn correct(root: &Path, done: &str, right: impl Fn(&State) -> Option<Row>, sound: impl Fn(&str) -> Option<&'static str>) -> io::Result<()> {
    let stamp = match std::fs::read_to_string(root.join(STAMP)) {
        Ok(stamp) => stamp,
        // Minecraft's own tables: no mod has blocks here.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if stamp.lines().any(|line| line.split_once(' ').is_some_and(|(_, name)| name == done)) {
        return Ok(());
    }
    let facts = std::fs::read_to_string(root.join("facts.json"))?;
    let own = format!("\"{}:", crate::ID);
    let mut ours = Vec::new();
    for (id, row) in rows(&facts, "states")?.into_iter().enumerate() {
        // Every row starts with the block's name, so most need no reading.
        if !row.contains(&own) {
            continue;
        }
        let row: Vec<&RawValue> = serde_json::from_str(row)?;
        let state: State = serde_json::from_str(row.get(4).ok_or_else(|| wrong("a state without its properties"))?.get())?;
        if let Some(row) = right(&state) {
            ours.push((id, row));
        }
    }
    drop(facts);
    let mut lengths = BTreeMap::from([(done, 2)]);
    type Change = fn(&str, Row) -> io::Result<String>;
    let tables: [(&str, Change); 3] = [("block-behaviours.json", behaviour), ("mob-data.json", mob), ("gameplay-facts.json", light)];
    for (name, change) in tables {
        let text = std::fs::read_to_string(root.join(name))?;
        let mut new = Vec::with_capacity(ours.len());
        if name == "block-behaviours.json" {
            for old in rows(&text, "blocks")?.into_iter().filter(|old| old.contains(&own)) {
                new.extend(sounds(old, &sound)?.map(|now| (old, now)));
            }
        }
        let rows = rows(&text, "states")?;
        for &(id, row) in &ours {
            let old = *rows.get(id).ok_or_else(|| wrong(format!("{name} is too short")))?;
            new.push((old, change(old, row)?));
        }
        new.sort_by_key(|(old, _)| old.as_ptr());
        let text = with(&text, &new);
        replace(root, name, &text)?;
        lengths.insert(name, text.len());
    }
    replace(root, done, "1\n")?;
    replace(root, STAMP, &stamped(&stamp, &lengths))
}

/// Horizon's list of files with other lengths, and with those it didn't have. Its last line counts the files.
fn stamped(stamp: &str, lengths: &BTreeMap<&str, usize>) -> String {
    let mut lines = stamp.lines();
    let mut out = format!("{}\n", lines.next().unwrap_or_default());
    let (mut missing, mut files) = (lengths.clone(), 0);
    missing.retain(|name, _| *name != "gameplay-facts.json" || stamp.contains(" gameplay-facts.json"));
    for line in lines.filter(|line| !line.starts_with("end ")) {
        files += 1;
        match line.split_once(' ').and_then(|(_, name)| missing.remove(name).map(|length| (length, name))) {
            Some((length, name)) => out.push_str(&format!("{length} {name}\n")),
            None => out.push_str(&format!("{line}\n")),
        }
    }
    for (name, length) in missing {
        files += 1;
        out.push_str(&format!("{length} {name}\n"));
    }
    out.push_str(&format!("end {files}\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOW: Row = Row { sturdy: 0, flags: 645, path: "OPEN", height: 0.061875 };

    #[test]
    fn only_our_rows_change_and_only_once() {
        let root = std::env::temp_dir().join(format!("{}-shapes-{}", crate::ID, std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let ours = format!("{}:low", crate::ID);
        let write = |name: &str, text: String| std::fs::write(root.join(name), text).unwrap();
        write("facts.json", format!(r#"{{"states":[["minecraft:air",true,false,"Block{{minecraft:air}}",{{"id":"minecraft:air"}}],["{ours}",false,false,"Block{{{ours}}}",{{"id":"{ours}","properties":{{"lit":"true"}}}}]],"defaults":[0]}}"#));
        write("block-behaviours.json", format!(r#"{{"blocks":[{{"name":"minecraft:air"}},{{"name":"{ours}","fields":{{"type":{{"doorOpen":"a","blockSoundSet":"b"}}}}}}],"states":[[0,34,0],[262143,5,0]],"fire":{{}}}}"#));
        write("mob-data.json", r#"{"states":[["OPEN",133,0.0],["BLOCKED",1912,1.0]]}"#.into());
        write("gameplay-facts.json", r#"{"states":[{"id":0,"shape_occlusion":true},{"id":1,"shape_occlusion":true,"hardness":0.1}]}"#.into());
        write(STAMP, "abc\n7 block-behaviours.json\n9 other.json\n7 mob-data.json\n7 gameplay-facts.json\nend 4\n".into());
        let right = |state: &State| {
            assert_eq!((state.block.as_str(), state.says("lit"), state.says("open")), (ours.as_str(), "true", ""));
            Some(LOW)
        };
        correct(&root, "done", right, |block| (block == ours).then_some("c")).unwrap();
        let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
        assert_eq!(read("block-behaviours.json"), format!(r#"{{"blocks":[{{"name":"minecraft:air"}},{{"fields":{{"type":{{"blockSoundSet":"b","doorClose":"c","doorOpen":"c"}}}},"name":"{ours}"}}],"states":[[0,34,0],[0,1,0]],"fire":{{}}}}"#));
        assert_eq!(read("mob-data.json"), r#"{"states":[["OPEN",133,0.0],["OPEN",645,0.061875]]}"#);
        let light: serde_json::Value = serde_json::from_str(&read("gameplay-facts.json")).unwrap();
        assert_eq!(light["states"][0]["shape_occlusion"], true);
        assert_eq!(light["states"][1]["shape_occlusion"], false);
        let stamp = read(STAMP);
        assert!(stamp.starts_with("abc\n") && stamp.ends_with("\nend 5\n") && stamp.contains("\n9 other.json\n"), "{stamp}");
        for line in stamp.lines().filter(|line| line.contains(".json") && !line.contains("other") || line.ends_with(" done")) {
            let (length, name) = line.split_once(' ').unwrap();
            assert_eq!(length.parse::<usize>().unwrap(), read(name).len(), "{name}");
        }
        correct(&root, "done", |_| panic!("asked twice"), |_| None).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }
}
