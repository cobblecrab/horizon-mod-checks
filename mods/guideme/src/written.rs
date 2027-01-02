//! Structures written as text, the way the game keeps them beside its code: `NbtUtils.structureToSnbt`.
use mod_api::{Compound, Tag};

/// From this version of the game's files on, a saved block has other names for its parts.
const NEW_NAMES: i32 = 5006;

/// How a file of this version names a block and what it's set to.
pub fn names(saved: &Compound) -> (&'static str, &'static str) {
    let version = match saved.get(&"DataVersion".into()) {
        Some(Tag::Int(version)) => *version,
        _ => -1,
    };
    match version >= NEW_NAMES {
        true => ("id", "properties"),
        false => ("Name", "Properties"),
    }
}

/// `NbtUtils.packStructureTemplate` for a structure that was just saved, which always has one list of blocks.
fn packed(mut saved: Compound) -> Compound {
    let (name, properties) = names(&saved);
    let states: Vec<Tag> = match saved.get(&"palette".into()) {
        Some(Tag::List(states)) => states
            .iter()
            .map(|state| Tag::String(short(state, name, properties).as_str().into()))
            .collect(),
        _ => Vec::new(),
    };
    let mut blocks = match saved.remove(&"blocks".into()) {
        Some(Tag::List(blocks)) => blocks,
        _ => Vec::new(),
    };
    for block in &mut blocks {
        if let Tag::Compound(block) = block {
            let at = match block.get(&"state".into()) {
                Some(Tag::Int(at)) => usize::try_from(*at).unwrap_or(usize::MAX),
                _ => 0,
            };
            if let Some(state) = states.get(at) {
                block.insert("state".into(), state.clone());
            }
        }
    }
    blocks.sort_by_key(place);
    saved.insert("palette".into(), Tag::List(states));
    saved.insert("data".into(), Tag::List(blocks));
    saved
}

/// Lowest layer first, then by x and z.
fn place(block: &Tag) -> [i32; 3] {
    let Some(Tag::List(place)) = block.get("pos") else {
        return [i32::MAX; 3];
    };
    let along = |axis: usize| match place.get(axis) {
        Some(Tag::Int(at)) => *at,
        _ => 0,
    };
    [along(1), along(0), along(2)]
}

/// `NbtUtils.packBlockState`: `minecraft:chest{facing:north,type:single}`.
fn short(state: &Tag, name: &str, properties: &str) -> String {
    let text = |tag: Option<&Tag>| match tag {
        Some(Tag::String(text)) => text.to_string_lossy(),
        _ => String::new(),
    };
    let mut short = text(state.get(name));
    if let Some(Tag::Compound(set)) = state.get(properties) {
        let mut set: Vec<String> = set
            .iter()
            .map(|(key, value)| (key.to_string_lossy(), text(Some(value))))
            .map(|(key, value)| format!("{key}:{value}"))
            .collect();
        // Its keys only have small letters and `_`, which sort before the `:` just like alone.
        set.sort_by(|a, b| a.split(':').next().cmp(&b.split(':').next()));
        short = format!("{short}{{{}}}", set.join(","));
    }
    short
}

/// `NbtUtils.structureToSnbt`. `plain` writes one value, such as `1b` or `"a"`, like the game does everywhere.
pub fn structure(saved: Compound, plain: &dyn Fn(&Tag) -> String) -> String {
    let mut out = String::new();
    let mut writer = Writer {
        plain,
        path: Vec::new(),
        out: &mut out,
    };
    writer.write(&Tag::Compound(packed(saved)), 0, true);
    out
}

/// `SnbtPrinterTagVisitor`.
struct Writer<'a> {
    plain: &'a dyn Fn(&Tag) -> String,
    path: Vec<String>,
    out: &'a mut String,
}

impl Writer<'_> {
    /// What stands on one line, with everything in it.
    fn on_one_line(&self) -> bool {
        let path = self.path.join(".");
        [
            "{}.size.[]",
            "{}.data.[].{}",
            "{}.palette.[].{}",
            "{}.entities.[].{}",
        ]
        .contains(&&*path)
    }

    /// The names that come first here.
    fn first(&self) -> &'static [&'static str] {
        match &*self.path.join(".") {
            "{}" => &[
                "DataVersion",
                "author",
                "size",
                "data",
                "entities",
                "palette",
                "palettes",
            ],
            "{}.data.[].{}" => &["pos", "state", "nbt"],
            "{}.entities.[].{}" => &["blockPos", "pos"],
            _ => &[],
        }
    }

    fn line(&mut self, depth: usize) {
        self.out.push('\n');
        for _ in 0..depth {
            self.out.push_str("    ");
        }
    }

    fn write(&mut self, tag: &Tag, depth: usize, lines: bool) {
        match tag {
            Tag::List(all) if all.is_empty() => self.out.push_str("[]"),
            Tag::Compound(all) if all.is_empty() => self.out.push_str("{}"),
            Tag::List(all) => {
                self.path.push("[]".into());
                let lines = lines && !self.on_one_line();
                self.out.push('[');
                for (at, tag) in all.iter().enumerate() {
                    self.between(at, depth + 1, lines);
                    self.write(tag, depth + 1, lines);
                }
                self.end(']', depth, lines);
            }
            Tag::Compound(all) => {
                self.path.push("{}".into());
                let lines = lines && !self.on_one_line();
                let first = self.first();
                let mut all: Vec<(String, &Tag)> = all
                    .iter()
                    .map(|(key, tag)| (key.to_string_lossy(), tag))
                    .collect();
                all.sort_by_cached_key(|(key, _)| {
                    let turn = first.iter().position(|known| known == key);
                    (
                        turn.unwrap_or(first.len()),
                        key.encode_utf16().collect::<Vec<_>>(),
                    )
                });
                self.out.push('{');
                for (at, (key, tag)) in all.into_iter().enumerate() {
                    self.between(at, depth + 1, lines);
                    let simple = |c: char| c.is_ascii_alphanumeric() || "._+-".contains(c);
                    match !key.is_empty() && key.chars().all(simple) {
                        true => self.out.push_str(&key),
                        false => self
                            .out
                            .push_str(&(self.plain)(&Tag::String(key.as_str().into()))),
                    }
                    self.out.push_str(": ");
                    self.path.push(key);
                    self.write(tag, depth + 1, lines);
                    self.path.pop();
                }
                self.end('}', depth, lines);
            }
            Tag::ByteArray(all) => {
                let all = all.iter().map(|one| format!("{}B", one.cast_signed()));
                self.numbers('B', all);
            }
            Tag::IntArray(all) => self.numbers('I', all.iter().map(i32::to_string)),
            Tag::LongArray(all) => self.numbers('L', all.iter().map(|one| format!("{one}L"))),
            tag => self.out.push_str(&(self.plain)(tag)),
        }
    }

    fn between(&mut self, at: usize, depth: usize, lines: bool) {
        if at > 0 {
            self.out.push(',');
        }
        match lines {
            true => self.line(depth),
            false if at > 0 => self.out.push(' '),
            false => {}
        }
    }

    fn end(&mut self, sign: char, depth: usize, lines: bool) {
        if lines {
            self.line(depth);
        }
        self.out.push(sign);
        self.path.pop();
    }

    fn numbers(&mut self, kind: char, all: impl Iterator<Item = String>) {
        let all: Vec<String> = all.map(|one| format!(" {one}")).collect();
        self.out.push_str(&format!("[{kind};{}]", all.join(",")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::nbt::Tag as Read;

    fn plain(tag: &Read) -> String {
        match tag {
            Read::Int(one) => one.to_string(),
            Read::Byte(one) => format!("{one}b"),
            Read::String(text) => format!("\"{}\"", text.to_string_lossy()),
            _ => unreachable!(),
        }
    }

    fn list(all: impl IntoIterator<Item = Tag>) -> Tag {
        Tag::List(all.into_iter().collect())
    }

    /// The text is what `/guideme exportstructure` of the original wrote in the real game.
    #[test]
    fn as_java_writes_it() {
        let text = |text: &str| Tag::String(text.into());
        let place = |place: [i32; 3]| list(place.map(Tag::Int));
        let block = |at, state| Tag::compound([("state", Tag::Int(state)), ("pos", place(at))]);
        for (version, name, properties) in
            [(4790, "Name", "Properties"), (5141, "id", "properties")]
        {
            let fence = Tag::compound([("west", text("false")), ("east", text("true"))]);
            let saved = Tag::compound([
                ("size", place([2, 1, 1])),
                ("entities", list([])),
                ("DataVersion", Tag::Int(version)),
                ("blocks", list([block([1, 0, 0], 1), block([0, 0, 0], 0)])),
                (
                    "palette",
                    list([
                        Tag::compound([(name, text("minecraft:stone"))]),
                        Tag::compound([(name, text("minecraft:oak_fence")), (properties, fence)]),
                    ]),
                ),
            ]);
            let Tag::Compound(saved) = saved else {
                unreachable!()
            };
            let wanted = format!(
                r#"{{
    DataVersion: {version},
    size: [2, 1, 1],
    data: [
        {{pos: [0, 0, 0], state: "minecraft:stone"}},
        {{pos: [1, 0, 0], state: "minecraft:oak_fence{{east:true,west:false}}"}}
    ],
    entities: [],
    palette: [
        "minecraft:stone",
        "minecraft:oak_fence{{east:true,west:false}}"
    ]
}}"#
            );
            assert_eq!(structure(saved, &plain), wanted);
        }
    }

    #[test]
    fn numbers_and_odd_names() {
        let saved = Tag::compound([
            ("a b", Tag::ByteArray(vec![1, 255])),
            ("ab", Tag::IntArray(vec![-1])),
            ("c", Tag::LongArray(Vec::new())),
            ("d", Tag::compound([("e", Tag::Byte(1))])),
        ]);
        let mut out = String::new();
        Writer {
            plain: &plain,
            path: Vec::new(),
            out: &mut out,
        }
        .write(&saved, 0, true);
        let wanted = "{\n    \"a b\": [B; 1B, -1B],\n    ab: [I; -1],\n    c: [L;],\n    d: {\n        e: 1b\n    }\n}";
        assert_eq!(out, wanted);
    }
}
