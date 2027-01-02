//! What a package holds, and the forms it's saved in.
use std::collections::BTreeMap;

use mod_api::{Compound, Tag};

/// The component of a package's item.
pub const COMPONENT: &str = "packingtape:contained_block";
const NAME: &str = "minecraft:custom_name";

/// A block with its properties, such as a chest that faces north.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub id: String,
    pub properties: BTreeMap<String, String>,
}

pub fn get<'a>(of: &'a Compound, key: &str) -> Option<&'a Tag> {
    of.get(&key.into())
}

pub fn word(of: &Compound, key: &str) -> Option<String> {
    match get(of, key)? {
        Tag::String(word) => Some(word.to_string_lossy()),
        _ => None,
    }
}

pub fn compound(of: &Compound, key: &str) -> Option<Compound> {
    match get(of, key)? {
        Tag::Compound(inner) => Some(inner.clone()),
        _ => None,
    }
}

impl Block {
    /// From `Name` and `Properties`, as Minecraft 26.1.2 saves a block, or 26.4.1's `id` and
    /// `properties`.
    pub fn read(nbt: &Compound) -> Option<Self> {
        let either = |new, old| get(nbt, new).map_or(old, |_| new);
        let id = word(nbt, either("id", "Name"))?;
        let properties = compound(nbt, either("properties", "Properties")).unwrap_or_default();
        let properties = properties.iter().filter_map(|(name, value)| match value {
            Tag::String(value) => Some((name.to_string_lossy(), value.to_string_lossy())),
            _ => None,
        });
        Some(Self { id, properties: properties.collect() })
    }

    /// As 26.4.1 saves it. A block without properties has none written.
    pub fn write(&self) -> Tag {
        let text = |text: &String| Tag::String(text.as_str().into());
        let mut nbt = vec![("id", text(&self.id))];
        if !self.properties.is_empty() {
            let properties = self.properties.iter().map(|(name, value)| (name.as_str(), text(value)));
            nbt.push(("properties", Tag::compound(properties)));
        }
        Tag::compound(nbt)
    }

    pub fn is(&self, property: &str, value: &str) -> bool {
        self.properties.get(property).is_some_and(|is| is == value)
    }

    /// The same block with another value for a property it has.
    pub fn with(&self, property: &str, value: &str) -> Self {
        let mut other = self.clone();
        if let Some(old) = other.properties.get_mut(property) {
            value.clone_into(old);
        }
        other
    }
}

/// The names of what a package saves: the block, what it kept, and which way the package faces,
/// one of six and one of four.
type Names = [&'static str; 4];
const IN_WORLD: Names = ["Block", "BlockEntity", "PreferredDirection", "PreferredHorizontal"];
const IN_ITEM: Names = ["state", "blockEntityTag", "preferredDirection", "preferredHorizontal"];

/// What a package holds, as it's saved. Without a block it holds nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Package {
    pub block: Compound,
    pub kept: Option<Compound>,
    pub facing: Option<String>,
    pub horizontal: Option<String>,
}

impl Package {
    /// Without a block, or without what it kept, the original doesn't read on.
    fn read(nbt: &Compound, names: Names) -> Option<Self> {
        let block = compound(nbt, names[0]).filter(|block| Block::read(block).is_some())?;
        let kept = compound(nbt, names[1]);
        let direction = |name| {
            let known = |name: &String| crate::rules::DIRECTIONS.iter().any(|(other, _)| other == name);
            word(nbt, name).filter(known).filter(|_| kept.is_some())
        };
        Some(Self { block, facing: direction(names[2]), horizontal: direction(names[3]), kept })
    }

    fn write(self, names: Names) -> Compound {
        let mut nbt = Compound::new();
        nbt.insert(names[0].into(), Tag::Compound(self.block));
        nbt.insert(names[1].into(), Tag::Compound(self.kept.unwrap_or_default()));
        for (name, direction) in [(names[2], self.facing), (names[3], self.horizontal)] {
            if let Some(direction) = direction {
                nbt.insert(name.into(), Tag::String(direction.as_str().into()));
            }
        }
        nbt
    }

    pub fn in_world(nbt: &Compound) -> Option<Self> {
        Self::read(nbt, IN_WORLD)
    }

    /// Makes a loaded package save what the original does from then on, and says whether that's something else than it
    /// had. One without a block that the game knows, or without what it kept, is empty and stays so, as in the original.
    /// `whole` gives a block as the game saves it, with every property. Java also always writes `components`.
    /// Thousands can be made in one tick, so what a package holds is never copied here.
    pub fn loaded(saved: &mut Compound, whole: impl Fn(&Compound) -> Option<Compound>) -> bool {
        let block = match (get(saved, IN_WORLD[0]), get(saved, IN_WORLD[1])) {
            (Some(Tag::Compound(block)), Some(Tag::Compound(_))) => whole(block).map(Tag::Compound),
            _ => None,
        };
        let has_all = get(saved, "components").is_some();
        let is_right = match &block {
            Some(block) => get(saved, IN_WORLD[0]) == Some(block),
            None => IN_WORLD.iter().all(|name| get(saved, name).is_none()),
        };
        if has_all && is_right {
            return false;
        }
        match block {
            Some(block) => drop(saved.insert(IN_WORLD[0].into(), block)),
            None => saved.retain(|name, _| IN_WORLD.iter().all(|known| *name != (*known).into())),
        }
        saved.entry("components".into()).or_insert_with(|| Tag::Compound(Compound::new()));
        true
    }

    /// The components that a loaded item keeps, when that's something else than it had: one that doesn't hold something
    /// whole that the game knows holds nothing from then on. Asked every tick, so it copies little.
    pub fn loaded_item(components: &Compound, whole: impl Fn(&Compound) -> Option<Compound>) -> Option<Compound> {
        let held = get(components, COMPONENT)?;
        let part = |part: usize| match held {
            Tag::Compound(held) => get(held, IN_ITEM[part]),
            _ => None,
        };
        let block = match (part(0), part(1)) {
            (Some(Tag::Compound(block)), Some(Tag::Compound(_))) => whole(block).map(Tag::Compound),
            _ => None,
        };
        if block.is_some() && block.as_ref() == part(0) {
            return None;
        }
        let mut components = components.clone();
        match (block, components.get_mut(&COMPONENT.into())) {
            (Some(block), Some(Tag::Compound(held))) => drop(held.insert(IN_ITEM[0].into(), block)),
            _ => drop(components.remove(&COMPONENT.into())),
        }
        Some(components)
    }

    /// From an item's components.
    pub fn in_item(components: &Compound) -> Option<Self> {
        Self::read(&compound(components, COMPONENT)?, IN_ITEM).filter(|package| package.kept.is_some())
    }

    /// The component for the item.
    pub fn component(self) -> Compound {
        [(COMPONENT.into(), Tag::Compound(self.write(IN_ITEM)))].into()
    }

    /// What the item of a package in the world gets, when it's broken: what it holds, and the package's own name.
    pub fn dropped(saved: &Compound) -> Compound {
        let mut components = Self::in_world(saved).map(Self::component).unwrap_or_default();
        let name = compound(saved, "components").and_then(|mut own| own.remove(&NAME.into()));
        components.extend(name.map(|name| (NAME.into(), name)));
        components
    }

    /// Puts this in the place of what a package in the world had saved. The game copies a placed item's components into
    /// the block. This one is saved in its own way, so the copy would only be old and double.
    pub fn put_in(self, saved: &mut Compound) {
        let mut components = compound(saved, "components").unwrap_or_default();
        components.remove(&COMPONENT.into());
        saved.insert("components".into(), Tag::Compound(components));
        for name in IN_WORLD {
            saved.remove(&name.into());
        }
        saved.extend(self.write(IN_WORLD));
    }
}

/// How many bytes Java counts for this in memory (`Tag.sizeInBytes`).
pub fn size(tag: &Tag) -> usize {
    match tag {
        Tag::End => 8,
        Tag::Byte(_) => 9,
        Tag::Short(_) => 10,
        Tag::Int(_) | Tag::Float(_) => 12,
        Tag::Long(_) | Tag::Double(_) => 16,
        Tag::ByteArray(all) => 24 + all.len(),
        Tag::IntArray(all) => 24 + 4 * all.len(),
        Tag::LongArray(all) => 24 + 8 * all.len(),
        Tag::String(text) => 36 + 2 * text.0.len(),
        Tag::List(all) => 36 + all.iter().map(|tag| 4 + size(tag)).sum::<usize>(),
        Tag::Compound(all) => size_of_all(all),
    }
}

pub fn size_of_all(all: &Compound) -> usize {
    48 + all.iter().map(|(name, tag)| 28 + 2 * name.0.len() + 36 + size(tag)).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Tag {
        Tag::String(text.into())
    }
    fn map<const N: usize>(entries: [(&str, Tag); N]) -> Compound {
        entries.into_iter().map(|(name, tag)| (name.into(), tag)).collect()
    }

    fn loaded(mut saved: Compound, whole: impl Fn(&Compound) -> Option<Compound>) -> Option<Compound> {
        Package::loaded(&mut saved, whole).then_some(saved)
    }

    #[test]
    fn a_block_is_saved_as_the_new_minecraft_does() {
        let old = map([("Name", text("minecraft:chest")), ("Properties", Tag::compound([("facing", text("east"))]))]);
        let block = Block::read(&old).unwrap();
        assert!(block.is("facing", "east"));
        let new = map([("id", text("minecraft:chest")), ("properties", Tag::compound([("facing", text("east"))]))]);
        assert_eq!(block.write(), Tag::Compound(new.clone()));
        assert_eq!(Block::read(&new), Some(block));
        let bare = Block { id: "minecraft:jukebox".into(), ..Block::default() };
        assert_eq!(bare.write(), Tag::compound([("id", text("minecraft:jukebox"))]));
        assert_eq!(Block::read(&map([])), None);
    }

    #[test]
    fn a_package_is_the_same_in_the_world_and_in_the_hand() {
        let block = map([("id", text("minecraft:barrel"))]);
        let kept = map([("Items", Tag::List(vec![]))]);
        let package = Package {
            block: block.clone(),
            kept: Some(kept.clone()),
            facing: Some("up".into()),
            horizontal: Some("west".into()),
        };
        let mut saved = map([
            ("PreferredDirection", text("down")),
            ("components", Tag::compound([("a", text("b")), (COMPONENT, text("old"))])),
        ]);
        package.clone().put_in(&mut saved);
        let wanted = map([
            ("Block", Tag::Compound(block.clone())),
            ("BlockEntity", Tag::Compound(kept.clone())),
            ("PreferredDirection", text("up")),
            ("PreferredHorizontal", text("west")),
            ("components", Tag::compound([("a", text("b"))])),
        ]);
        assert_eq!(saved, wanted);
        assert_eq!(Package::in_world(&saved), Some(package.clone()));
        let item = package.clone().component();
        let wanted = map([
            ("state", Tag::Compound(block)),
            ("blockEntityTag", Tag::Compound(kept)),
            ("preferredDirection", text("up")),
            ("preferredHorizontal", text("west")),
        ]);
        assert_eq!(item, map([(COMPONENT, Tag::Compound(wanted))]));
        assert_eq!(Package::in_item(&item), Some(package));
    }

    #[test]
    fn what_misses_stops_the_reading() {
        let block = || ("Block", Tag::compound([("id", text("minecraft:barrel"))]));
        let facing = || ("PreferredDirection", text("up"));
        assert_eq!(Package::in_world(&map([("BlockEntity", Tag::compound([("a", text("b"))])), facing()])), None);
        let half = Package::in_world(&map([block(), facing()])).unwrap();
        assert_eq!((half.kept.clone(), half.facing.clone()), (None, None));
        // The item of such a half package holds an empty one.
        let Some(Tag::Compound(item)) = get(&half.component(), COMPONENT).cloned() else { panic!() };
        assert_eq!(compound(&item, "blockEntityTag"), Some(Compound::new()));
        let odd = map([block(), ("BlockEntity", Tag::Compound(map([]))), ("PreferredDirection", text("sideways"))]);
        assert_eq!(Package::in_world(&odd).unwrap().facing, None);
    }

    /// The game that these tests know: a barrel faces up when nothing else is said, and nothing is called `gone:box`.
    fn whole(block: &Compound) -> Option<Compound> {
        let mut block = Block::read(block).filter(|block| block.id != "gone:box")?;
        block.properties.entry("facing".into()).or_insert("up".into());
        let Tag::Compound(block) = block.write() else { panic!() };
        Some(block)
    }
    fn barrel(facing: Option<&str>) -> Tag {
        let properties = facing.map(|facing| ("properties", Tag::compound([("facing", text(facing))])));
        Tag::compound([("id", text("minecraft:barrel"))].into_iter().chain(properties))
    }

    #[test]
    fn a_package_forgets_what_the_game_does_not_know() {
        let gone = || Tag::compound([("id", text("gone:box"))]);
        let kept = || ("BlockEntity", Tag::compound([("a", text("b"))]));
        let more = || ("components", Tag::compound([(NAME, text("Box"))]));
        let none = || ("components", Tag::Compound(map([])));
        let right = || ("Block", barrel(Some("up")));
        assert_eq!(loaded(map([right(), kept(), more()]), whole), None);
        assert_eq!(loaded(map([right(), kept()]), whole), Some(map([right(), kept(), none()])));
        let facing = ("PreferredDirection", text("up"));
        assert_eq!(loaded(map([("Block", gone()), kept(), facing, more()]), whole), Some(map([more()])));
        assert_eq!(loaded(map([right(), more()]), whole), Some(map([more()])));
        assert_eq!(loaded(map([]), whole), Some(map([none()])));
        assert_eq!(loaded(map([none()]), whole), None);

        let name = || (NAME, text("Box"));
        let item = |held: Tag| Package::loaded_item(&map([(COMPONENT, held), name()]), whole);
        let kept = || ("blockEntityTag", Tag::Compound(map([])));
        assert_eq!(item(Tag::compound([("state", barrel(Some("up"))), kept()])), None);
        assert_eq!(item(Tag::compound([("state", gone()), kept()])), Some(map([name()])));
        assert_eq!(item(Tag::compound([("state", barrel(Some("up")))])), Some(map([name()])));
        assert_eq!(item(text("odd")), Some(map([name()])));
        assert_eq!(Package::loaded_item(&map([name()]), whole), None);
    }

    #[test]
    fn a_block_gets_the_properties_that_nobody_typed() {
        let kept = |name| (name, Tag::Compound(map([])));
        let saved = |facing| map([("Block", barrel(facing)), kept("BlockEntity"), kept("components")]);
        assert_eq!(loaded(saved(None), whole), Some(saved(Some("up"))));
        let item = |facing| map([(COMPONENT, Tag::compound([("state", barrel(facing)), kept("blockEntityTag")]))]);
        assert_eq!(Package::loaded_item(&item(None), whole), Some(item(Some("up"))));
    }

    #[test]
    fn a_broken_package_keeps_its_name() {
        let named = |all: &mut Compound| all.insert("components".into(), Tag::compound([(NAME, text("Box")), ("a", text("b"))]));
        let mut empty = map([]);
        assert_eq!(Package::dropped(&empty), map([]));
        named(&mut empty);
        assert_eq!(Package::dropped(&empty), map([(NAME, text("Box"))]));
        let mut full = map([("Block", barrel(None)), ("BlockEntity", Tag::Compound(map([])))]);
        named(&mut full);
        assert_eq!(Package::in_item(&Package::dropped(&full)), Package::in_world(&full));
        assert_eq!(get(&Package::dropped(&full), NAME), Some(&text("Box")));
    }

    /// Worked out by hand from the numbers in Minecraft's `NbtUtils` classes.
    #[test]
    fn sizes_are_what_java_counts() {
        assert_eq!(size_of_all(&map([])), 48);
        assert_eq!(size_of_all(&map([("ab", Tag::Byte(1))])), 48 + 28 + 4 + 36 + 9);
        assert_eq!(size(&text("héy")), 36 + 6);
        assert_eq!(size(&Tag::List(vec![Tag::Int(1), Tag::Int(2)])), 36 + 8 + 24);
        for (tag, bytes) in [
            (Tag::End, 8),
            (Tag::Short(1), 10),
            (Tag::Long(1), 16),
            (Tag::Float(0), 12),
            (Tag::Double(0), 16),
            (Tag::ByteArray(vec![1; 3]), 27),
            (Tag::IntArray(vec![1; 3]), 36),
            (Tag::LongArray(vec![1; 3]), 48),
        ] {
            assert_eq!(size(&tag), bytes, "{tag:?}");
        }
    }
}
