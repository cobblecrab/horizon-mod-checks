//! What a framed block keeps: its camos and what was put on it. The original's `FramedBlockEntity`.
use crate::camo::{self, Camo};
use crate::fluid;

use mod_api::{BlockKey, BlockMetadata, Compound, Host, HostBlockStates, Tag};

const FLAGS: &str = "flags";
const PARTS: [&str; 4] = ["glowing", "intangible", "reinforced", "emissive"];
pub const CAMOS: [&str; 2] = ["camo", "camo_two"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// One for each half; a block with one camo has only the first.
    pub camos: [Option<Camo>; 2],
    pub overlay: Option<String>,
    /// Glowstone dust was put on it.
    pub glowing: bool,
    pub intangible: bool,
    pub reinforced: bool,
    /// Glow paste was put on it.
    pub emissive: bool,
    pub special: Special,
}

/// What only one kind of block keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Special {
    #[default]
    None,
    /// The colour of a target's rings, by its number.
    Rings(u8),
    /// The plant in a flower pot. `None`: no plant.
    Plant(Option<BlockKey>),
    /// How far a collapsible block is pushed in: `bent::corners` or `bent::sides`.
    Pushed(i32),
    /// How high the first half of an adjustable double block is, in sixteenths.
    Halved(i32),
    /// Who put a one-way window down.
    Owned(Option<u128>),
    /// What hangs in an item frame, as it is saved, how many eighths it is turned, and the original's `map_tick_offset`.
    Held { item: Option<Compound>, rotation: i8, offset: i32 },
}

const RINGS: &str = "overlay_color";
const PLANT: &str = "flower";
pub const PUSHED: &str = "offsets";
const HALVED: &str = "first_height";
const OWNER: &str = "owner";
const HELD: &str = "item";
const TURNED: &str = "rotation";
const TICKS: &str = "map_tick_offset";
const AIR: &str = "minecraft:air";
/// `DyeColor.getTextColor`.
const COLORS: [u32; 16] = [
    16777215, 16738335, 16711935, 10141901, 16776960, 12582656, 16738740, 8421504, 13882323, 65535, 10494192, 255, 9127187, 65280, 16711680, 0,
];

impl Special {
    const HELD: Self = Self::Held { item: None, rotation: 0, offset: 0 };

    /// What `block` keeps when nobody changed it.
    pub fn new(block: &str) -> Self {
        match block {
            "framedblocks:framed_target" => Self::Rings(14),
            "framedblocks:framed_flower_pot" => Self::Plant(None),
            "framedblocks:framed_collapsible_block" | "framedblocks:framed_collapsible_copycat_block" => Self::Pushed(0),
            "framedblocks:framed_one_way_window" => Self::Owned(None),
            "framedblocks:framed_item_frame" | "framedblocks:framed_glowing_item_frame" => Self::HELD,
            _ if block.starts_with("framedblocks:framed_adj_double_") => Self::Halved(8),
            _ => Self::None,
        }
    }

    /// What was sent to a player's game: only the blocks that keep something have it.
    fn sent(tag: &Compound) -> Self {
        let has = |name: &str| tag.contains_key(&name.into());
        let kinds =
            [(RINGS, Self::Rings(14)), (PLANT, Self::Plant(None)), (PUSHED, Self::Pushed(0)), (HALVED, Self::Halved(8)), (OWNER, Self::Owned(None)), (HELD, Self::HELD)];
        kinds.into_iter().find(|(name, _)| has(name)).map_or(Self::None, |(_, kind)| kind)
    }

    fn save<'a>(&self, name: impl Fn(BlockKey) -> Option<&'a str>, tag: &mut Compound) {
        match self {
            Self::None => {}
            Self::Held { item, rotation, offset } => {
                tag.insert(HELD.into(), Tag::Compound(item.clone().unwrap_or_default()));
                tag.insert(TURNED.into(), Tag::Byte(*rotation));
                tag.insert(TICKS.into(), Tag::Int(*offset));
            }
            Self::Rings(color) => {
                tag.insert(RINGS.into(), Tag::Int(i32::from(*color)));
            }
            Self::Pushed(offsets) => {
                tag.insert(PUSHED.into(), Tag::Int(*offsets));
            }
            Self::Halved(height) => {
                tag.insert(HALVED.into(), Tag::Int(*height));
            }
            // `UUIDUtil.CODEC`: four numbers, the first of them the highest.
            Self::Owned(owner) => {
                if let Some(owner) = owner {
                    tag.insert(OWNER.into(), Tag::IntArray([96, 64, 32, 0].map(|by| (owner >> by) as i32).into()));
                }
            }
            Self::Plant(plant) => {
                let id = plant.and_then(name).unwrap_or(AIR);
                tag.insert(PLANT.into(), Tag::String(id.into()));
            }
        }
    }

    fn read(&mut self, block: impl Fn(&str) -> Option<BlockKey>, tag: &Compound) {
        let int = |name: &str| tag.get(&name.into()).and_then(number).map(|id| id as i32);
        match self {
            Self::None => {}
            Self::Held { item, rotation, offset } => {
                *item = match tag.get(&HELD.into()) {
                    Some(Tag::Compound(saved)) if !saved.is_empty() => Some(saved.clone()),
                    _ => None,
                };
                *rotation = int(TURNED).unwrap_or(0) as i8;
                *offset = int(TICKS).unwrap_or(0);
            }
            Self::Pushed(offsets) => *offsets = int(PUSHED).unwrap_or(0),
            Self::Halved(height) => *height = int(HALVED).unwrap_or(8),
            Self::Owned(owner) => {
                *owner = match tag.get(&OWNER.into()) {
                    Some(Tag::IntArray(parts)) if parts.len() == 4 => Some(parts.iter().fold(0, |id, part| id << 32 | u128::from(*part as u32))),
                    _ => None,
                }
            }
            Self::Rings(color) => {
                // `DyeColor.byId`: a number there is no colour for is white.
                if let Some(id) = int(RINGS) {
                    *color = u8::try_from(id).ok().filter(|id| *id < 16).unwrap_or(0);
                }
            }
            Self::Plant(plant) => {
                *plant = match tag.get(&PLANT.into()) {
                    Some(Tag::String(id)) if id.to_string_lossy() != AIR => block(&id.to_string_lossy()),
                    _ => None,
                }
            }
        }
    }
}

/// A whole number as Java reads it from any kind of number.
fn number(tag: &Tag) -> Option<i64> {
    Some(match tag {
        Tag::Float(value) => f32::from_bits(*value).floor() as i64,
        Tag::Double(value) => f64::from_bits(*value).floor() as i64,
        Tag::Byte(value) => i64::from(*value),
        Tag::Short(value) => i64::from(*value),
        Tag::Int(value) => i64::from(*value),
        Tag::Long(value) => *value,
        _ => return None,
    })
}

fn on(tag: Option<&Tag>) -> bool {
    tag.and_then(number).is_some_and(|value| value as i8 != 0)
}

impl Frame {
    /// Without the second half that a command gave a block that has only one.
    pub fn halves(mut self, double: bool) -> Self {
        if !double {
            self.camos[1] = None;
        }
        self
    }

    /// The colour of a target's rings.
    pub fn ring_color(&self) -> u32 {
        let Special::Rings(color) = self.special else { return COLORS[14] };
        COLORS[usize::from(color)]
    }

    fn parts(&self) -> [bool; 4] {
        [self.glowing, self.intangible, self.reinforced, self.emissive]
    }

    fn camos(&self, metadata: &dyn BlockMetadata, double: bool, tag: &mut Compound) {
        for (name, camo) in CAMOS.into_iter().zip(&self.camos).take(if double { 2 } else { 1 }) {
            let camo = match camo {
                Some(camo) => camo.write(metadata),
                None => [("type".into(), Tag::String(camo::EMPTY.into()))].into(),
            };
            tag.insert(name.into(), Tag::Compound(camo));
        }
        if let Some(overlay) = &self.overlay {
            tag.insert("overlay".into(), Tag::String(overlay.as_str().into()));
        }
    }

    /// As it is saved.
    pub fn save(&self, metadata: &dyn BlockMetadata, double: bool) -> Compound {
        let mut tag = Compound::new();
        self.camos(metadata, double, &mut tag);
        for (name, on) in PARTS.into_iter().zip(self.parts()) {
            tag.insert(name.into(), Tag::Byte(on.into()));
        }
        self.special.save(|block| metadata.name(block).ok(), &mut tag);
        tag
    }

    /// A new one of the block `own` as it is saved: nothing in it yet.
    pub fn fresh(own: &str, double: bool) -> Compound {
        let empty = || Tag::Compound([("type".into(), Tag::String(camo::EMPTY.into()))].into());
        let camos = CAMOS.into_iter().take(if double { 2 } else { 1 }).map(|name| (name.into(), empty()));
        let mut tag = camos.chain(PARTS.map(|name| (name.into(), Tag::Byte(0)))).collect();
        Special::new(own).save(|_| None, &mut tag);
        tag
    }

    /// As a saved one of the block `own`, or, without that, as one that was sent.
    /// `isIntangible`: whether everybody walks through it, and nobody can point at it without the right tool. Only with the setting for it
    /// on. Without that a frame that is made so stays as solid as any.
    pub fn is_passed(&self, block: &crate::tables::Block) -> bool {
        self.intangible && crate::settings::server().intangibility && block.can_be_intangible()
    }

    pub fn read(own: Option<&str>, metadata: &dyn BlockMetadata, block: impl Fn(&str) -> Option<BlockKey>, tag: &Compound) -> Self {
        let get = |name: &str| tag.get(&name.into());
        let camos = CAMOS.map(|name| Camo::read(metadata, &block, get(name)?));
        let overlay = match get("overlay") {
            Some(Tag::String(id)) if !id.0.is_empty() => Some(id.to_string_lossy()),
            _ => None,
        };
        let parts = match get(FLAGS) {
            Some(Tag::Byte(flags)) => [0, 1, 2, 3].map(|bit| flags >> bit & 1 != 0),
            _ => PARTS.map(|name| on(get(name))),
        };
        let [glowing, intangible, reinforced, emissive] = parts;
        let mut special = own.map_or_else(|| Special::sent(tag), Special::new);
        special.read(&block, tag);
        Self { camos, overlay, glowing, intangible, reinforced, emissive, special }
    }

    pub fn of(host: &dyn Host, own: Option<&str>, tag: &Compound) -> Self {
        for camo in CAMOS.iter().filter_map(|name| tag.get(&(*name).into())) {
            fluid::learn_saved(host, camo);
        }
        // A name without a mod's in front is the game's own.
        let block = |id: &str| if id.contains(':') { host.block_key(id) } else { host.block_key(&format!("minecraft:{id}")) };
        Self::read(own, &host.block_states(), block, tag)
    }
}

/// What a player's game is sent of what is saved: everything that can be seen.
pub fn sent(saved: &Compound) -> Compound {
    let mut tag: Compound = CAMOS
        .into_iter()
        .chain(["overlay", RINGS, PLANT, PUSHED, HALVED, OWNER, HELD, TURNED])
        .chain(crate::sign::SEEN)
        .chain([crate::tank::FLUID])
        .filter_map(|name| Some((name.into(), saved.get(&name.into())?.clone())))
        .collect();
    let flags = PARTS.into_iter().enumerate().fold(0, |flags, (bit, name)| flags | i8::from(on(saved.get(&name.into()))) << bit);
    tag.insert(FLAGS.into(), Tag::Byte(flags));
    // A player's game lays this over what it has: what is gone has to be said.
    tag.entry("overlay".into()).or_insert_with(|| Tag::String("".into()));
    tag
}
