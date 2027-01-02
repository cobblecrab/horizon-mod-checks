//! What the tape and the packages do, free of game types, so it can be tested. `game.rs` connects it to the game.
use std::collections::BTreeMap;

use mod_api::{Compound, Tag};

use crate::contents::{self, Block, Package};
use crate::settings::Settings;

pub const PACKAGE: &str = "packingtape:packaged_block";
/// The whitelist and the blacklist: tags for blocks, and tags for the kinds of block entity.
const ALLOWED: &str = "packingtape:te_whitelist";
const REFUSED: &str = "packingtape:te_blacklist";
/// The kinds whose data only an operator may set (`BlockEntityType.OP_ONLY_CUSTOM_DATA`).
const FOR_OPERATORS: [&str; 6] = [
    "minecraft:command_block",
    "minecraft:lectern",
    "minecraft:sign",
    "minecraft:hanging_sign",
    "minecraft:mob_spawner",
    "minecraft:trial_spawner",
];

pub type Pos = [i32; 3];

/// The directions in Minecraft's own order.
pub const DIRECTIONS: [(&str, Pos); 6] = [
    ("down", [0, -1, 0]),
    ("up", [0, 1, 0]),
    ("north", [0, 0, -1]),
    ("south", [0, 0, 1]),
    ("west", [-1, 0, 0]),
    ("east", [1, 0, 0]),
];

fn step(direction: &str) -> Option<Pos> {
    Some(DIRECTIONS.iter().find(|(name, _)| *name == direction)?.1)
}
fn named(step: Pos) -> &'static str {
    DIRECTIONS.iter().find(|(_, other)| *other == step).map_or("north", |(name, _)| name)
}
pub fn opposite(direction: &str) -> &'static str {
    named(step(direction).unwrap_or_default().map(|part| -part))
}
/// The direction a look goes most (`Direction.getApproximateNearest`). The first wins when two are as near.
pub fn nearest(look: [f64; 3]) -> &'static str {
    let (mut best, mut most) = ("north", 0.0);
    for (name, step) in DIRECTIONS {
        let along: f32 = (0..3).map(|i| look[i] as f32 * step[i] as f32).sum();
        if along > most {
            (best, most) = (name, along);
        }
    }
    best
}

/// What the rules ask the world, and do in it.
pub trait World {
    fn block(&self, pos: Pos) -> Option<Block>;
    /// The block as the game knows it, or none when it doesn't.
    fn known(&self, saved: &Compound) -> Option<Block>;
    /// The kind of block entity such a block has.
    fn kind(&self, block: &Block) -> Option<String>;
    fn is_air(&self, block: &Block) -> bool;
    /// The values a property of a block can have.
    fn values(&self, block: &Block, property: &str) -> Vec<String>;
    fn block_in_tag(&self, block: &Block, tag: &str) -> bool;
    fn kind_in_tag(&self, kind: &str, tag: &str) -> bool;
    /// What the block entity here saves (`BlockEntity.saveWithoutMetadata`).
    fn saved(&self, pos: Pos) -> Compound;
    /// Takes the block here away with everything in it, and puts a package in its place. False when the game refuses.
    fn wrap(&mut self, pos: Pos, package: Package) -> bool;
    /// Sets a block and tells the neighbours and the players.
    fn set(&mut self, pos: Pos, block: &Block);
    /// The same, without what the old block does when it goes, and without drops.
    fn unwrap(&mut self, pos: Pos, block: &Block);
    fn clear(&mut self, pos: Pos);
    /// Lays this over what the block entity here saves, and loads it.
    fn fill(&mut self, pos: Pos, kept: Compound);
}

fn is_allowed(world: &impl World, block: &Block, kind: &str) -> bool {
    world.block_in_tag(block, ALLOWED) || world.kind_in_tag(kind, ALLOWED)
}

/// Whether the tape refuses a block (`ConfigValues.isBlockEntityBlocked`).
pub fn is_refused(world: &impl World, block: &Block, kind: &str) -> bool {
    if world.block_in_tag(block, ALLOWED) {
        return false;
    }
    if world.block_in_tag(block, REFUSED) {
        return true;
    }
    if world.kind_in_tag(kind, ALLOWED) {
        return false;
    }
    FOR_OPERATORS.contains(&kind) || world.kind_in_tag(kind, REFUSED)
}

/// Whether this is one of the game's chests, which are the only blocks that can be half of a double one.
fn is_chest(world: &impl World, block: &Block) -> bool {
    block.properties.contains_key("type")
        && ["single", "left", "right"].iter().all(|half| world.values(block, "type").iter().any(|value| value == half))
}

#[derive(Debug, PartialEq)]
pub enum Packed {
    Done,
    Refused,
    /// How many bytes there are.
    TooBig(usize),
}

/// Packs the block here. It has to be one that keeps something.
pub fn pack(world: &mut impl World, pos: Pos, settings: Settings) -> Packed {
    let Some(block) = world.block(pos) else { return Packed::Refused };
    let Some(kind) = world.kind(&block) else { return Packed::Refused };
    if is_refused(world, &block, &kind) {
        return Packed::Refused;
    }
    let block = if is_chest(world, &block) { block.with("type", "single") } else { block };
    let mut kept = world.saved(pos);
    // Java always writes this one, also when there is nothing in it.
    kept.entry("components".into()).or_insert_with(|| Tag::Compound(Compound::new()));
    let bytes = contents::size_of_all(&kept);
    if bytes > settings.size as usize {
        return Packed::TooBig(bytes);
    }
    let Tag::Compound(block) = block.write() else { return Packed::Refused };
    match world.wrap(pos, Package { block, kept: Some(kept), ..Package::default() }) {
        true => Packed::Done,
        false => Packed::Refused,
    }
}

/// Turns the package here back into what it holds. False when it holds nothing, and it's gone.
pub fn unpack(world: &mut impl World, pos: Pos, sneaks: bool, is_operator: bool) -> bool {
    let package = Package::in_world(&world.saved(pos));
    let held = package.and_then(|package| Some((world.known(&package.block)?, package.kept.clone()?, package)));
    let Some((mut block, kept, package)) = held else {
        world.clear(pos);
        return false;
    };
    if let Some(facing) = facing_property(world, &block) {
        let values = world.values(&block, facing);
        let can = |direction: &Option<String>| direction.clone().filter(|direction| values.contains(direction));
        if let Some(direction) = can(&package.facing).or_else(|| can(&package.horizontal)) {
            block = block.with(facing, &direction);
        }
        if !sneaks && is_chest(world, &block) {
            block = beside(world, pos, block);
        }
    }
    world.unwrap(pos, &block);
    let there = world.block(pos).and_then(|block| Some((world.kind(&block)?, block)));
    if let Some((kind, block)) = there
        && (is_operator || !FOR_OPERATORS.contains(&kind.as_str()) || is_allowed(world, &block, &kind))
    {
        world.fill(pos, kept);
    }
    true
}

/// The property that turns a block, when it holds directions (`PackagedBlock.findFacingProperty`).
fn facing_property(world: &impl World, block: &Block) -> Option<&'static str> {
    ["facing", "rotation"].into_iter().find(|name| {
        let values = world.values(block, name);
        !values.is_empty() && values.iter().all(|value| step(value).is_some())
    })
}

/// Joins a chest to a single one beside it: clockwise first, then the other side.
fn beside(world: &mut impl World, pos: Pos, block: Block) -> Block {
    let facing = block.properties.get("facing").cloned().unwrap_or_default();
    let Some([x, _, z]) = step(&facing) else { return block };
    for (side, theirs, ours) in [([-z, 0, x], "right", "left"), ([z, 0, -x], "left", "right")] {
        let there = [pos[0] + side[0], pos[1], pos[2] + side[2]];
        let Some(other) = world.block(there) else { continue };
        if other.id == block.id && other.is("type", "single") && other.is("facing", &facing) {
            world.set(there, &other.with("type", theirs));
            return block.with("type", ours);
        }
    }
    block
}

/// The off hand's slot in a player's inventory.
pub const OFF_HAND: u32 = 40;

/// Takes the paper for one use from the slots that have some: from the off hand, or else the first slot. The original
/// (`TapeItem.usePaper`) forgets to stop after the off hand and takes a second one (map, D106).
pub fn use_paper(paper: &mut BTreeMap<u32, u32>) {
    let first = paper.iter().find(|(_, count)| **count > 0).map(|(slot, _)| *slot);
    let slot = if paper.get(&OFF_HAND).is_some_and(|count| *count > 0) { Some(OFF_HAND) } else { first };
    if let Some(count) = slot.and_then(|slot| paper.get_mut(&slot)) {
        *count -= 1;
    }
}

/// The damage of a roll after one more use, or none when that was the last.
pub fn after_use(damage: u32, uses: i32) -> Option<u32> {
    let uses = uses.max(0) as u32;
    let damage = (damage.min(uses) + 1).min(uses);
    (damage < uses).then_some(damage)
}

/// The damage of the roll that a crafting table or a crafter makes of two used ones (`RepairItemRecipe.assemble`). It can be
/// worn out: Java gives that one too. The numbers go round as Java's do, with a setting above 429 million.
pub fn joined(damages: [u32; 2], uses: i32) -> u32 {
    let uses = uses.max(0);
    let [first, second] = damages.map(|damage| uses - damage.min(uses as u32) as i32);
    let left = first.wrapping_add(second).wrapping_add(uses.wrapping_mul(5) / 100);
    uses.wrapping_sub(left).clamp(0, uses) as u32
}

/// The bar under a used roll: how wide of 13, and its colour.
pub fn bar(damage: u32, uses: i32) -> Option<(i32, u32)> {
    let uses = uses.max(0);
    let damage = (damage.min(uses as u32)) as i32;
    if damage == 0 {
        return None;
    }
    let (damage, uses) = (damage as f32, uses as f32);
    // Java's `Math.round`: a half goes up.
    let width = ((13.0 - damage * 13.0 / uses) + 0.5).floor() as i32;
    let hue = ((uses - damage) / uses).max(0.0) / 3.0;
    Some((width.clamp(0, 13), colour(hue)))
}

/// `Mth.hsvToRgb` with a full colour, from red through yellow to green.
fn colour(hue: f32) -> u32 {
    let sixth = (hue * 6.0) as i32 % 6;
    let rest = hue * 6.0 - sixth as f32;
    let part = |of: f32| (of.clamp(0.0, 1.0) * 255.0) as i32 as u32;
    match sixth {
        0 => 0xFF_0000 | part(1.0 - (1.0 - rest)) << 8,
        1 => part(1.0 - rest) << 16 | 0xFF00,
        _ => 0xFF00 | part(1.0 - (1.0 - rest)),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const HERE: Pos = [0, 64, 0];
    const OPEN: Settings = Settings::DEFAULT;

    /// A world of a few blocks. What each kind is, and can be, comes from `block`.
    #[derive(Default)]
    struct Small {
        blocks: HashMap<Pos, Block>,
        saved: HashMap<Pos, Compound>,
        tags: Vec<(&'static str, &'static str)>,
        log: Vec<String>,
    }

    fn block(text: &str) -> Block {
        let (id, rest) = text.split_once('[').unwrap_or((text, "]"));
        let pairs = rest.trim_end_matches(']').split(',').filter_map(|pair| pair.split_once('='));
        let properties = pairs.map(|(name, value)| (name.to_owned(), value.to_owned())).collect();
        Block { id: format!("minecraft:{id}"), properties }
    }
    fn nbt(name: &str, value: i32) -> Compound {
        [(name.into(), Tag::Int(value))].into()
    }
    fn saved_as(text: &str) -> Compound {
        let Tag::Compound(saved) = block(text).write() else { panic!() };
        saved
    }

    impl World for Small {
        fn block(&self, pos: Pos) -> Option<Block> {
            self.blocks.get(&pos).cloned()
        }
        fn known(&self, saved: &Compound) -> Option<Block> {
            Block::read(saved).filter(|block| block.id != "minecraft:from_a_mod_that_is_gone")
        }
        fn kind(&self, block: &Block) -> Option<String> {
            let kinds = ["chest", "hopper", "dispenser", "lectern", "spawner", "banner"];
            let kind = kinds.into_iter().find(|kind| block.id == format!("minecraft:{kind}"))?;
            Some(if kind == "spawner" { "minecraft:mob_spawner".to_owned() } else { format!("minecraft:{kind}") })
        }
        fn is_air(&self, block: &Block) -> bool {
            block.id == "minecraft:air"
        }
        fn values(&self, block: &Block, property: &str) -> Vec<String> {
            let four = "north south west east";
            let values = match (block.id.trim_start_matches("minecraft:"), property) {
                ("chest", "facing") | ("lectern", "facing") => four.to_owned(),
                ("chest", "type") => "single left right".to_owned(),
                ("slab", "type") => "top bottom double".to_owned(),
                ("hopper", "facing") => format!("down {four}"),
                ("dispenser", "facing") => "north east south west up down".to_string(),
                ("banner", "rotation") => "0 1 2 3".to_owned(),
                _ => String::new(),
            };
            values.split_whitespace().map(str::to_owned).collect()
        }
        fn block_in_tag(&self, block: &Block, tag: &str) -> bool {
            self.tags.iter().any(|(of, name)| block.id == format!("minecraft:{of}") && tag.ends_with(name))
        }
        fn kind_in_tag(&self, kind: &str, tag: &str) -> bool {
            self.tags.iter().any(|(of, name)| of.strip_prefix("kind ").is_some_and(|of| kind.ends_with(of)) && tag.ends_with(name))
        }
        fn saved(&self, pos: Pos) -> Compound {
            self.saved.get(&pos).cloned().unwrap_or_default()
        }
        fn wrap(&mut self, pos: Pos, package: Package) -> bool {
            self.blocks.insert(pos, Block { id: PACKAGE.into(), ..Block::default() });
            let mut saved = Compound::new();
            package.put_in(&mut saved);
            self.saved.insert(pos, saved);
            true
        }
        fn set(&mut self, pos: Pos, block: &Block) {
            self.log.push(format!("set {pos:?}"));
            self.blocks.insert(pos, block.clone());
        }
        fn unwrap(&mut self, pos: Pos, block: &Block) {
            self.log.push("unwrap".into());
            self.saved.remove(&pos);
            self.blocks.insert(pos, block.clone());
        }
        fn clear(&mut self, pos: Pos) {
            self.blocks.insert(pos, super::tests::block("air"));
        }
        fn fill(&mut self, pos: Pos, kept: Compound) {
            self.log.push("fill".into());
            self.saved.insert(pos, kept);
        }
    }

    fn with(blocks: &[(Pos, &str)]) -> Small {
        let blocks = blocks.iter().map(|(pos, text)| (*pos, block(text))).collect();
        Small { blocks, ..Small::default() }
    }
    /// A world with one package.
    fn package(held: &str, facing: Option<&str>, horizontal: Option<&str>) -> Small {
        let mut world = Small::default();
        let turned = |direction: Option<&str>| direction.map(str::to_owned);
        let (facing, horizontal) = (turned(facing), turned(horizontal));
        world.wrap(HERE, Package { block: saved_as(held), kept: Some(nbt("kept", 7)), facing, horizontal });
        world
    }

    #[test]
    fn packing_and_opening_gives_the_same_block() {
        let mut world = with(&[(HERE, "chest[facing=east,type=single,waterlogged=true]")]);
        world.saved.insert(HERE, nbt("Items", 3));
        let before = world.blocks[&HERE].clone();
        assert_eq!(pack(&mut world, HERE, OPEN), Packed::Done);
        assert_eq!(world.blocks[&HERE].id, PACKAGE);
        let held = Package::in_world(&world.saved[&HERE]).unwrap();
        assert_eq!((held.facing, held.horizontal), (None, None));
        assert!(unpack(&mut world, HERE, false, false));
        assert_eq!(world.blocks[&HERE], before);
        // Java always writes `components`, and what was there is still there.
        let mut wanted = nbt("Items", 3);
        wanted.insert("components".into(), Tag::Compound(Compound::new()));
        assert_eq!(world.saved[&HERE], wanted);
        assert_eq!(world.log, ["unwrap", "fill"]);
    }

    #[test]
    fn half_a_double_chest_is_packed_as_a_single_one() {
        for half in ["left", "right", "single"] {
            let mut world = with(&[(HERE, &format!("chest[facing=north,type={half}]"))]);
            assert_eq!(pack(&mut world, HERE, OPEN), Packed::Done);
            let held = Package::in_world(&world.saved[&HERE]).unwrap();
            assert!(Block::read(&held.block).unwrap().is("type", "single"));
        }
        let slab = block("slab[type=double]");
        assert!(!is_chest(&with(&[]), &slab));
    }

    #[test]
    fn the_size_counts_up_to_the_limit() {
        let mut world = with(&[(HERE, "hopper[facing=down]")]);
        // An empty one still has `components`: 48, and 28 + 2 * 10 + 36 + 48.
        let limit = |size| Settings { size, ..OPEN };
        assert_eq!(pack(&mut world, HERE, limit(179)), Packed::TooBig(180));
        assert_eq!(world.blocks[&HERE].id, "minecraft:hopper");
        assert_eq!(pack(&mut world, HERE, limit(180)), Packed::Done);
    }

    #[test]
    fn the_lists_say_what_can_be_packed() {
        type Tags = &'static [(&'static str, &'static str)];
        let cases: [(&str, Tags, bool); 9] = [
            ("chest", &[], true),
            ("lectern", &[], false),
            ("spawner", &[], false),
            ("chest", &[("chest", REFUSED)], false),
            ("chest", &[("kind chest", REFUSED)], false),
            ("chest", &[("chest", REFUSED), ("kind chest", ALLOWED)], false),
            ("chest", &[("chest", REFUSED), ("chest", ALLOWED)], true),
            ("lectern", &[("kind lectern", ALLOWED), ("kind lectern", REFUSED)], true),
            ("lectern", &[("lectern", ALLOWED)], true),
        ];
        for (name, tags, can) in cases {
            let mut world = Small { tags: tags.to_vec(), ..with(&[(HERE, name)]) };
            let packed = pack(&mut world, HERE, OPEN);
            assert_eq!(packed, if can { Packed::Done } else { Packed::Refused }, "{name} {tags:?}");
        }
    }

    #[test]
    fn what_was_packed_turns_to_the_player() {
        for (held, facing, horizontal, wanted) in [
            ("dispenser[facing=north]", Some("up"), Some("west"), "dispenser[facing=up]"),
            ("chest[facing=north,type=single]", Some("up"), Some("west"), "chest[facing=west,type=single]"),
            ("hopper[facing=north]", Some("down"), Some("west"), "hopper[facing=down]"),
            ("hopper[facing=north]", Some("up"), Some("west"), "hopper[facing=west]"),
            ("dispenser[facing=south]", None, None, "dispenser[facing=south]"),
            ("banner[rotation=3]", Some("east"), Some("east"), "banner[rotation=3]"),
        ] {
            let mut world = package(held, facing, horizontal);
            assert!(unpack(&mut world, HERE, false, false));
            assert_eq!(world.blocks[&HERE], block(wanted));
        }
    }

    #[test]
    fn a_chest_joins_the_one_beside_it() {
        let single = "chest[facing=north,type=single]";
        let (east, west) = ([1, 64, 0], [-1, 64, 0]);
        let open = |beside: &[(Pos, &str)], sneaks| {
            let mut world = package(single, None, None);
            world.blocks.extend(beside.iter().map(|(pos, text)| (*pos, block(text))));
            assert!(unpack(&mut world, HERE, sneaks, false));
            let half = |pos| world.blocks.get(&pos).and_then(|block| block.properties.get("type").cloned());
            [west, HERE, east].map(|pos| half(pos).unwrap_or_default())
        };
        assert_eq!(open(&[(east, single)], false), ["", "left", "right"]);
        assert_eq!(open(&[(west, single)], false), ["left", "right", ""]);
        // Clockwise of the front comes first.
        assert_eq!(open(&[(west, single), (east, single)], false), ["single", "left", "right"]);
        assert_eq!(open(&[(east, single)], true), ["", "single", "single"]);
        assert_eq!(open(&[(east, "chest[facing=south,type=single]")], false), ["", "single", "single"]);
        assert_eq!(open(&[(east, "chest[facing=north,type=left]")], false), ["", "single", "left"]);
        assert_eq!(open(&[(east, "trapped_chest[facing=north,type=single]")], false), ["", "single", "single"]);
        assert_eq!(open(&[([0, 64, 1], single), ([0, 64, -1], single)], false), ["", "single", ""]);
    }

    #[test]
    fn a_block_for_operators_comes_back_empty() {
        for (tags, is_operator, filled) in [
            (vec![], false, false),
            (vec![], true, true),
            (vec![("lectern", ALLOWED)], false, true),
            (vec![("kind lectern", ALLOWED)], false, true),
        ] {
            let mut world = Small { tags, ..package("lectern[facing=north]", None, None) };
            assert!(unpack(&mut world, HERE, false, is_operator));
            assert_eq!(world.saved.contains_key(&HERE), filled);
        }
    }

    #[test]
    fn an_empty_package_disappears() {
        let mut half = Small::default();
        half.wrap(HERE, Package { block: saved_as("chest"), ..Package::default() });
        half.saved.get_mut(&HERE).unwrap().remove(&"BlockEntity".into());
        let gone = package("from_a_mod_that_is_gone", None, None);
        for mut world in [with(&[(HERE, "stone")]), half, gone] {
            assert!(!unpack(&mut world, HERE, false, false));
            assert!(world.is_air(&world.blocks[&HERE]));
        }
    }

    #[test]
    fn a_use_takes_one_paper_and_the_off_hand_goes_first() {
        for (before, after) in [
            (vec![(3, 5), (7, 2)], vec![(3, 4), (7, 2)]),
            // The original takes another one from slot 3 here.
            (vec![(3, 5), (40, 2)], vec![(3, 5), (40, 1)]),
            (vec![(40, 2)], vec![(40, 1)]),
            (vec![(40, 1), (41, 4)], vec![(40, 0), (41, 4)]),
            (vec![(38, 1), (40, 3)], vec![(38, 1), (40, 2)]),
            (vec![(38, 0), (41, 1)], vec![(38, 0), (41, 0)]),
        ] {
            let mut paper: BTreeMap<u32, u32> = before.iter().copied().collect();
            use_paper(&mut paper);
            assert_eq!(paper, after.into_iter().collect(), "{before:?}");
        }
    }

    #[test]
    fn a_roll_lasts_as_often_as_the_setting_says() {
        let lasts = |uses| {
            let (mut damage, mut times) = (Some(0), 0);
            while let Some(now) = damage {
                (damage, times) = (after_use(now, uses), times + 1);
            }
            times
        };
        assert_eq!([0, 1, 2, 8, 100].map(lasts), [1, 1, 2, 8, 100]);
        // One that was used more often than a new, lower setting allows goes at its next use.
        assert_eq!((after_use(5, 3), after_use(5, 8)), (None, Some(6)));
        assert_eq!(after_use(0, i32::MAX - 1), Some(1));
    }

    /// Worked out by hand from `RepairItemRecipe.assemble`: what is left of both, and a twentieth of a whole roll, rounded down.
    #[test]
    fn two_used_rolls_become_one() {
        assert_eq!(joined([6, 7], 8), 5);
        // The twentieth: 0 of 8, 5 of 100.
        assert_eq!(joined([90, 80], 100), 65);
        // Never better than new, and Java gives a roll that is worn out too.
        assert_eq!((joined([1, 2], 8), joined([8, 8], 8)), (0, 8));
        // Worn more than a new, lower setting allows, counts as worn out.
        assert_eq!((joined([15, 3], 8), joined([15, 20], 8)), (3, 8));
        assert_eq!(joined([3, 4], 0), 0);
        // 5 times 429496730 is 2147483650, one too many for Java: it goes round to -2147483646.
        assert_eq!(joined([429_496_730, 429_496_730], 429_496_730), 429_496_730);
        assert_eq!(joined([429_496_730, 429_496_730], 429_496_729), 408_021_893);
    }

    /// Worked out by hand from `Item.getBarWidth`, `getBarColor` and `Mth.hsvToArgb`.
    #[test]
    fn the_bar_goes_from_green_to_red() {
        assert_eq!(bar(0, 8), None);
        assert_eq!(bar(3, 0), None);
        // 13 - 13/8 = 11.375, and a hue of 7/24: a quarter down from yellow to green.
        assert_eq!(bar(1, 8), Some((11, 0x3FFF00)));
        assert_eq!(bar(4, 8), Some((7, 0xFFFF00)));
        assert_eq!(bar(6, 8), Some((3, 0xFF7F00)));
        assert_eq!(bar(8, 8), Some((0, 0xFF0000)));
        assert_eq!(bar(20, 8), bar(8, 8));
    }

    #[test]
    fn a_look_has_one_nearest_direction() {
        for (look, wanted) in [
            ([0.0, -1.0, 0.0], "down"),
            ([0.1, 0.9, 0.2], "up"),
            ([-0.8, 0.3, 0.4], "west"),
            ([0.5, 0.0, 0.5], "south"),
            ([0.0, 0.0, 0.0], "north"),
        ] {
            assert_eq!(nearest(look), wanted, "{look:?}");
        }
        assert_eq!(DIRECTIONS.map(|(name, _)| opposite(name)), ["up", "down", "south", "north", "east", "west"]);
    }
}
