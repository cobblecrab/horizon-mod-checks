//! A framed block behaves like what is in it: how it burns, how slippery it is, what an explosion does to it, its colour on a map and
//! in a beacon's beam, and how it sounds. What `IFramedBlock`, `FramedBlockEntity` and `FramedDoubleBlockEntity` of the original hand on
//! to their camos.
use crate::camo::{self, Camo};
use crate::cut::Dir;
use crate::draw::store;
use crate::frame::Frame;
use crate::tables::{Block, Bounds, Half, State, tables};
use crate::{bent, entity, fluid, held, overlays, settings, states};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::thread::ThreadId;

use mod_api::{
    BlockEntityRef, BlockKey, BlockMetadata, BlockPos, ClientHost, BlockSoundCause, BlockSoundType, BlockState, BlockStates, CanEntityDestroyEvent, ExplosionResistanceEvent, Host, HostBlockStates, HostSide,
    Identifier, LevelHost, LevelRef, LevelSide, MapColorEvent, SoundPlay, SoundSource, SoundTypeV2Event, Tag,
};

/// How slippery the two camos are. Where the game asks, nobody can say so any more.
type Slip = [Option<f32>; 2];

struct Kept {
    state: BlockState,
    frame: Arc<Frame>,
    slip: Slip,
    /// The camo in a half of a door as it is saved, for the item of the whole door.
    door: Option<Tag>,
    /// The block entity whose data was found to say just this. Another one in its place has another number.
    whole: Option<BlockEntityRef>,
}

pub fn slip(blocks: &BlockStates<'_>, frame: &Frame) -> Slip {
    [0, 1].map(|half: usize| blocks.friction(frame.camos[half].as_ref()?.state))
}

/// What a server's frames have in them, by level and place, so that nobody has to read what is saved for every flame and every ray of
/// an explosion.
static KEPT: RwLock<Option<HashMap<&'static str, HashMap<[i32; 3], Kept>>>> = RwLock::new(None);

pub fn keep(blocks: &BlockStates<'_>, level: &'static str, pos: [i32; 3], state: BlockState, frame: &Frame, whole: Option<BlockEntityRef>) {
    // `states::known` needs it once.
    let _ = states::of(blocks, state);
    let kept = Kept { state, frame: Arc::new(frame.clone()), slip: slip(blocks, frame), door: half_of_door(blocks, state, frame), whole };
    held::keep(level, pos, state, &frame.special);
    KEPT.write().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().entry(level).or_default().insert(pos, kept);
}

/// Which intangible frames show for what this player has in the main hand: those with a block in them, and those with a fluid.
static SHOWS: AtomicU8 = AtomicU8::new(0);

/// Each tick of a player's own game.
pub fn look_in_hand(host: &dyn ClientHost) {
    if settings::server().intangibility {
        let [blocks, fluids] = host.local_held_stack(mod_api::Hand::Main).map_or([false; 2], |stack| crate::entity::shows_passed(host, &stack));
        SHOWS.store(u8::from(blocks) | u8::from(fluids) << 1, Ordering::Relaxed);
    }
}

/// The frames of the server that somebody made intangible.
pub fn intangible() -> Vec<(&'static str, [i32; 3])> {
    let kept = KEPT.read().unwrap_or_else(|e| e.into_inner());
    let of = |(level, frames): (&&'static str, &HashMap<[i32; 3], Kept>)| {
        let level = *level;
        frames.iter().filter(|(_, kept)| kept.frame.intangible).map(move |(pos, _)| (level, *pos)).collect::<Vec<_>>()
    };
    kept.iter().flatten().flat_map(of).collect()
}

/// The block and its state, for a half of a door.
fn door(state: BlockState) -> Option<(&'static Block, State)> {
    let (number, own) = states::known(state)?;
    let block = &tables().blocks[usize::from(number)];
    matches!(block.kind, "framed_door" | "framed_iron_door").then_some((block, own))
}

fn half_of_door(blocks: &BlockStates<'_>, state: BlockState, frame: &Frame) -> Option<Tag> {
    door(state)?;
    let empty = || [("type".into(), Tag::String(camo::EMPTY.into()))].into();
    Some(Tag::Compound(frame.camos[0].as_ref().map_or_else(empty, |camo| camo.write(blocks))))
}

/// Where the other half is of the door that `state` at `pos` is one of.
pub fn other_half(pos: [i32; 3], state: BlockState) -> Option<[i32; 3]> {
    let (block, own) = door(state)?;
    Some([pos[0], pos[1] + if block.get(own, "half") == Some("upper") { -1 } else { 1 }, pos[2]])
}

/// `FramedDoorBlockEntity.collectCamoComponents`: what is in both halves of the door that `state` at `pos` is one of, the lower one first.
/// `None` for all other blocks. Also right after it was broken.
pub fn both_halves(level: &str, pos: [i32; 3], state: BlockState, own_camo: Option<&Tag>) -> Option<Vec<Tag>> {
    let (block, own) = door(state)?;
    let upper = block.get(own, "half") == Some("upper");
    let there = other_half(pos, state)?;
    let kept = KEPT.read().unwrap_or_else(|e| e.into_inner());
    let other = kept.as_ref().and_then(|kept| kept.get(level)?.get(&there)).filter(|other| other.state.block() == state.block() && other.state != state);
    let empty = || Tag::Compound([("type".into(), Tag::String(camo::EMPTY.into()))].into());
    let (own_camo, other) = (own_camo.cloned().unwrap_or_else(empty), other.and_then(|other| other.door.clone()).unwrap_or_else(empty));
    Some(if upper { vec![other, own_camo] } else { vec![own_camo, other] })
}

/// The state of the frame at `pos`, for where nobody else knows it.
pub fn state_at(level: &str, pos: [i32; 3]) -> Option<BlockState> {
    Some(KEPT.read().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(level)?.get(&pos)?.state)
}

/// What the frame at `pos` has in it, once the server has it loaded.
pub fn frame_at(level: &str, pos: [i32; 3]) -> Option<Arc<Frame>> {
    Some(Arc::clone(&KEPT.read().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(level)?.get(&pos)?.frame))
}

/// The same without reading what `entity` keeps, when that was read or written already.
pub fn known(level: &str, pos: [i32; 3], entity: BlockEntityRef) -> Option<Arc<Frame>> {
    let kept = KEPT.read().unwrap_or_else(|e| e.into_inner());
    let there = kept.as_ref()?.get(level)?.get(&pos)?;
    (there.whole == Some(entity)).then(|| Arc::clone(&there.frame))
}

pub fn forget(level: &str, pos: [i32; 3]) {
    held::forget(level, pos);
    if let Some(level) = KEPT.write().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|kept| kept.get_mut(level)) {
        level.remove(&pos);
    }
}

pub fn clear() {
    held::clear();
    *KEPT.write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// One of the mod's blocks and the original's state for `state`.
fn block(metadata: &dyn BlockMetadata, state: BlockState) -> Option<(&'static Block, State)> {
    let (number, own) = states::of(metadata, state)?;
    Some((&tables().blocks[usize::from(number)], own))
}

/// A frame in the world, for the game's own rules: also for the mixins in `src/mixins` and `src/game/like.rs`.
pub struct There {
    block: &'static Block,
    own: State,
    frame: Arc<Frame>,
}

const OBSIDIAN: f32 = 1200.0;

impl There {
    /// The frame at `pos` in a server's `level`, or without one in a player's own game. `None` when `state` isn't one of the mod's
    /// blocks, or when nothing is known about it.
    pub fn new(metadata: &dyn BlockMetadata, state: BlockState, level: Option<&str>, pos: [i32; 3]) -> Option<Self> {
        let (block, own) = block(metadata, state)?;
        let frame = match level {
            None => store::get(pos)?.frame.clone(),
            Some(level) => KEPT.read().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(level)?.get(&pos)?.frame.clone(),
        };
        Some(Self { block, own, frame })
    }

    /// The blocks inside the two halves. A block with one camo has it twice.
    fn inside(&self) -> [Option<BlockState>; 2] {
        let camo = |half: usize| self.frame.camos[half].as_ref().map(|camo| camo.state);
        [camo(0), if self.block.double() { camo(1) } else { camo(0) }]
    }

    /// Every camo once, an empty one too.
    fn each(&self) -> Vec<Option<BlockState>> {
        self.inside()[..if self.block.double() { 2 } else { 1 }].to_vec()
    }

    /// The camos that count for what happens on top.
    fn on_top(&self) -> Vec<Option<BlockState>> {
        self.halves_on_top().iter().map(|half| self.inside()[*half]).collect()
    }

    fn halves_on_top(&self) -> &'static [usize] {
        match if self.block.double() { self.block.top(self.own) } else { Half::First } {
            Half::Second => &[1],
            Half::Both => &[0, 1],
            _ => &[0],
        }
    }

    /// `getCamo(side, null)`.
    pub fn on_side(&self, side: Dir) -> Option<BlockState> {
        let [first, second] = self.inside();
        if !self.block.double() {
            return first;
        }
        match self.block.camo_half(tables(), self.own, side, None) {
            Half::First => first,
            Half::Second => second,
            _ => None,
        }
    }

    /// How well fire takes to it (`getFireSpreadSpeed`) and how fast it burns away (`getFlammability`), by those of what is inside.
    pub fn fire(&self, odds: impl Fn(BlockState) -> (i32, i32)) -> (i32, i32) {
        if self.frame.reinforced || settings::server().fireproof {
            return (0, 0);
        }
        let [first, second] = self.inside().map(|camo| camo.map(&odds));
        if !self.block.double() {
            return first.unwrap_or((5, 20));
        }
        // An empty first half says "nothing", but an empty second half says "never".
        let second = second.unwrap_or((0, 0));
        first.map_or(second, |first| (first.0.min(second.0), first.1.min(second.1)))
    }

    /// Whether a fire holds on to `side` of it (`isCamoFlammable`), which a double frame can do without ever burning away.
    pub fn holds_fire(&self, side: Dir, burns: impl Fn(BlockState) -> bool) -> bool {
        // Both go by the same rule.
        self.lava(side, burns)
    }

    /// `isCamoIgnitedByLava`. An empty frame is wood.
    pub fn lava(&self, side: Dir, ignites: impl Fn(BlockState) -> bool) -> bool {
        if self.frame.reinforced || settings::server().fireproof {
            return false;
        }
        match self.on_side(side) {
            Some(camo) => ignites(camo),
            None => self.each().into_iter().flatten().all(ignites),
        }
    }

    /// The block a plant on `side` stands on; `None` when that side isn't one whole camo.
    pub fn soil(&self, side: Dir) -> Option<BlockState> {
        let [first, second] = self.inside();
        if !self.block.double() {
            return first;
        }
        match self.block.solidity(self.own, side) {
            Half::First => first,
            Half::Second => second,
            _ => None,
        }
    }

    /// `getCamoExplosionResistance`. An empty half is as strong as an empty framed cube.
    fn resistance(&self, of: impl Fn(BlockState) -> f32) -> f32 {
        let cube = tables().block("framedblocks:framed_cube").map_or(2.0, |cube| cube.resistance);
        let one = |camo: Option<BlockState>| camo.map_or(cube, &of);
        let [first, second] = self.inside().map(one);
        let own = if self.frame.reinforced { first.max(OBSIDIAN) } else { first };
        let all = if self.block.double() { own.max(second) } else { own };
        // What an explosion goes through as if it were air is as strong as the frame.
        if all > 0.0 { all } else { self.block.resistance }
    }

    /// `getMapColor`; `None` leaves the frame's own.
    fn map_color(&self, of: impl Fn(BlockState) -> u8, rgb: impl Fn(u8) -> Option<[u8; 3]>) -> Option<u8> {
        let mut colors = self.on_top().into_iter().flatten().map(of);
        let first = colors.next()?;
        Some(colors.next().map_or(first, |second| average(rgb, first, second)))
    }

    /// `doesBlockOccludeBeaconBeam`: most blocks go by their shape, those with rules of the game's own by themselves.
    fn stops_beam(&self) -> bool {
        let name = self.block.id.strip_prefix("framedblocks:framed_").unwrap_or_default();
        match name {
            "trapdoor" | "iron_trapdoor" => !self.block.is(self.own, "open"),
            "large_button" | "large_stone_button" => self.block.get(self.own, "face") != Some("wall"),
            "collapsible_block" => matches!(self.block.get(self.own, "face"), Some("none" | "up" | "down")),
            "collapsible_copycat_block" => bent::stops_beam(&self.frame.special),
            "stairs" | "target" | "bouncy_cube" | "chiseled_bookshelf" | "redstone_block" | "hopper" | "wall" => true,
            "bars" | "fence" | "pane" | "lever" | "flower_pot" | "ladder" => false,
            _ if name.ends_with("lantern") || name.ends_with("sign") || name.ends_with("rail") => false,
            _ if name.ends_with("pressure_plate") || name.ends_with("rail_slope") => true,
            _ => self.fills_beam(),
        }
    }

    /// `ShapeUtils.occludesBeaconBeam`: what of the shape is in the beam reaches all its sides.
    fn fills_beam(&self) -> bool {
        const FROM: f32 = 5.0 / 16.0;
        const TO: f32 = 11.0 / 16.0;
        let shape = &tables().shapes[usize::from(self.block.shape(self.own))];
        let within = |b: &&Bounds| [0, 2].into_iter().all(|axis| b[axis] < TO && b[axis + 3] > FROM);
        let touches = |test: fn(&Bounds) -> bool| shape.iter().filter(within).any(test);
        touches(|b| b[0] <= FROM) && touches(|b| b[2] <= FROM) && touches(|b| b[3] >= TO) && touches(|b| b[5] >= TO)
    }

    /// The boxes of its outline, as someone sees it who can point at it.
    pub fn outline(&self) -> Vec<[f64; 6]> {
        match bent::of(&self.frame.special, (tables().number(self.block.id).unwrap_or(0), self.own), false) {
            Some(bent) => bent::boxes(bent),
            None => tables().shapes[usize::from(self.block.shape(self.own))].iter().map(|one| one.map(f64::from)).collect(),
        }
    }

    /// Whether the player can point at it only because of what is in the main hand: everybody walks through it.
    pub fn shows_for_tool(&self) -> bool {
        let [blocks, fluids] = [0, 1].map(|bit| SHOWS.load(Ordering::Relaxed) >> bit & 1 != 0);
        let with = |camo: &Camo| if fluid::is_one(camo.state.block()) { fluids } else { blocks };
        // What shows them all sets both.
        self.frame.is_passed(self.block) && (blocks && fluids || self.frame.camos.iter().flatten().any(with))
    }

    /// The colour a beacon's beam gets, by those of what is inside.
    pub fn beam(&self, color: impl Fn(BlockState) -> Option<u32>) -> Option<u32> {
        if !self.stops_beam() {
            return None;
        }
        match self.inside().map(|camo| camo.and_then(&color)) {
            [one, _] if !self.block.double() => one,
            [Some(one), Some(two)] => {
                let part = |by: u32| (((one >> by & 255) + (two >> by & 255)) / 2) << by;
                Some(part(16) | part(8) | part(0))
            }
            [one, two] => one.or(two),
        }
    }

    /// `canEntityDestroyCamo`: whether something that breaks blocks leaves the frame alone, as it would leave alone what is in it.
    /// `immune` is asked about blocks, and with `None` about obsidian.
    fn spared(&self, immune: impl Fn(Option<BlockState>) -> bool) -> bool {
        self.frame.reinforced && immune(None) || self.each().into_iter().flatten().any(|camo| immune(Some(camo)))
    }

    /// `one_way_window`: the side its glass is on.
    fn glass_side(&self) -> Option<&'static str> {
        self.block.id.ends_with("one_way_window").then(|| self.block.get(self.own, "face")).flatten().filter(|side| *side != "none")
    }

    /// The crumbs that fly off when it is hit or breaks: for each half those of the block in it, and those of what a paint roller put over
    /// it. An empty one has those of an empty framed cube.
    pub fn crumbs_off(&self, metadata: &dyn BlockMetadata) -> Vec<Crumb> {
        if self.block.id.ends_with("item_frame") || self.frame.is_passed(self.block) {
            return Vec::new();
        }
        let cube = cube(metadata);
        let overlay = self.frame.overlay.as_deref().filter(|name| !name.is_empty());
        let half = |half: usize| [self.crumb_in(half).or(cube.map(Crumb::Of)), overlay.map(|name| Crumb::Cover(name.into()))];
        let halves = 0..if self.block.double() { 2 } else { 1 };
        let glass = self.glass_side().and_then(|_| GLASS.get().copied().flatten()).map(Crumb::Of);
        glass.into_iter().chain(halves.flat_map(half).flatten()).collect()
    }

    /// The same for someone who runs over it or lands on it: there a covered upper side has only the crumbs of what covers it.
    pub fn crumbs_on_top(&self, metadata: &dyn BlockMetadata) -> Vec<Crumb> {
        if self.frame.is_passed(self.block) {
            return Vec::new();
        }
        if self.glass_side() == Some("up") {
            return GLASS.get().copied().flatten().map(Crumb::Of).into_iter().collect();
        }
        let up = 1 << Dir::Up as u8;
        let covers = |name: &&str| overlays::cover(name).is_some_and(|cover| cover.top(self.block, self.own) & up != 0);
        let overlay = self.frame.overlay.as_deref().filter(covers);
        let cube = cube(metadata);
        let half = |half: &usize| overlay.map(|name| Crumb::Cover(name.into())).or_else(|| self.crumb_in(*half)).or(cube.map(Crumb::Of));
        self.halves_on_top().iter().filter_map(half).collect()
    }

    fn crumb_in(&self, half: usize) -> Option<Crumb> {
        let camo = self.frame.camos[half].as_ref()?;
        Some(camo.fluid().map_or(Crumb::Of(camo.state), |id| Crumb::Fluid(id.as_str().into())))
    }
}

/// What a crumb is of.
#[derive(Clone)]
pub enum Crumb {
    Of(BlockState),
    /// What a paint roller put on, by its name.
    Cover(Arc<str>),
    /// A fluid, by its name.
    Fluid(Arc<str>),
}

/// The game makes crumbs a bit darker than their colour. These don't get that: `BlockOverlayParticle` only has it for a colour of its own.
/// A crumb's colour with one of these in front goes its own way (`src/mixins/like_flies.rs`).
pub const BRIGHT: u32 = 0x5A << 24;
/// A crumb that gives light: of lava.
pub const GLOWS: u32 = 0x5B << 24;

/// How much darker than `color` a crumb is, and whether it gives light. `None`: one like all others.
pub fn crumb_marked(color: u32) -> Option<(f32, bool)> {
    match color & 0xFF00_0000 {
        BRIGHT => Some((1.0, false)),
        GLOWS => Some((0.6, true)),
        _ => None,
    }
}

/// What the clear side of a one-way window is made of (`FramedOneWayWindowBlock.GLASS_DUMMY_CAMO`).
static GLASS: OnceLock<Option<BlockState>> = OnceLock::new();

/// How strong the frame at `event.pos` is against an explosion.
pub fn explosion(host: &dyn LevelHost, event: &ExplosionResistanceEvent<'_>) -> Option<f32> {
    let blocks = host.block_states();
    let there = there(host, event.explosion.dimension, [event.pos.x, event.pos.y, event.pos.z], event.state)?;
    Some(there.resistance(|camo| blocks.explosion_resistance(camo).unwrap_or(0.0)))
}

/// A frame of a server, also when what it has in it isn't kept yet.
fn there(host: &dyn LevelHost, level: &str, pos: [i32; 3], state: BlockState) -> Option<There> {
    let blocks = host.block_states();
    let (block, own) = block(&blocks, state)?;
    let kept = KEPT.read().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|kept| Some(kept.get(level)?.get(&pos)?.frame.clone()));
    let frame = kept.or_else(|| read(host, block, pos));
    Some(There { block, own, frame: frame.unwrap_or_default() })
}

fn read(host: &dyn LevelHost, block: &Block, pos: [i32; 3]) -> Option<Arc<Frame>> {
    let name = |id: &str| if id.contains(':') { id.to_owned() } else { format!("minecraft:{id}") };
    let data = host.block_entity_data_at(pos)?;
    Some(Arc::new(Frame::read(Some(block.id), &host.block_states(), |id| Some(host.block_state_id(&name(id))?.block()), &data).halves(block.double())))
}

/// The frame at `pos` of a level that a server plays with.
fn played(host: &dyn Host, level: LevelRef, pos: BlockPos, state: BlockState) -> Option<There> {
    There::new(&host.block_states(), state, Some(level.dimension_id()), [pos.x, pos.y, pos.z])
}

/// The colour of the frame on a map.
pub fn on_map(host: &dyn Host, event: &mut MapColorEvent) {
    let Some(level) = host.level(event.dimension.key().id()) else { return };
    let blocks = host.block_states();
    // The third of a colour's four shades is the colour itself.
    let rgb = |id: u8| blocks.map_color_rgba(id * 4 + 2).map(|c| [c[0], c[1], c[2]]);
    if let Some(there) = played(host, level, event.pos, event.state)
        && let Some(color) = there.map_color(|camo| blocks.map_color(camo).unwrap_or(0), rgb)
    {
        event.color = color;
    }
}

/// The dragon and the wither leave alone what they would leave alone without a frame.
pub fn destroy(host: &dyn Host, event: &CanEntityDestroyEvent) -> Option<bool> {
    let tag = match &*event.entity.kind(host)?.id(host) {
        "minecraft:ender_dragon" => "minecraft:dragon_immune",
        "minecraft:wither" | "minecraft:wither_skull" => "minecraft:wither_immune",
        _ => return None,
    };
    let there = played(host, event.entity.level(host)?, event.pos, event.state)?;
    let immune = entity::tagged(host, tag);
    let obsidian = host.block_key("minecraft:obsidian");
    there.spared(|camo| camo.map(BlockState::block).or(obsidian).is_some_and(|block| immune.contains(&block))).then_some(false)
}

/// `getCamoFriction` of a block whose camos are as slippery as `slip` says; `own` is that of the frame.
fn slippery(block: &Block, state: State, slip: Slip, own: f32) -> f32 {
    let [first, second] = slip.map(|slip| slip.unwrap_or(own));
    match if block.double() { block.top(state) } else { Half::First } {
        Half::Second => second,
        Half::Both => first.max(second),
        _ => first,
    }
}

/// How slippery the frame at `pos` is. Java knows in which level this is asked, Horizon doesn't say: that only matters when two
/// dimensions have a frame at the very same place, with other blocks in them. Then it is as slippery as an empty one.
pub fn friction(server: bool, pos: [i32; 3], state: BlockState, own: f32) -> f32 {
    let Some((number, state)) = states::known(state) else { return own };
    let of = |slip: Slip| slippery(&tables().blocks[usize::from(number)], state, slip, own);
    if !server {
        return store::get(pos).map_or(own, |look| of(look.slip));
    }
    let kept = KEPT.read().unwrap_or_else(|e| e.into_inner());
    let mut all = kept.iter().flat_map(HashMap::values).filter_map(|level| Some(of(level.get(&pos)?.slip)));
    let first = all.next().unwrap_or(own);
    if all.all(|other| other == first) { first } else { own }
}

/// `ColorUtils.average`: the map colour closest to the middle of two. `rgb` is how a colour looks.
fn average(rgb: impl Fn(u8) -> Option<[u8; 3]>, one: u8, two: u8) -> u8 {
    static KNOWN: Mutex<Option<HashMap<(u8, u8), u8>>> = Mutex::new(None);
    if one == 0 || two == 0 {
        return 0;
    }
    if one == two {
        return one;
    }
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    *known.get_or_insert_default().entry((one.min(two), one.max(two))).or_insert_with(|| {
        let color = |id: u8| rgb(id).map(|c| c.map(i32::from));
        let (Some(one), Some(two)) = (color(one), color(two)) else { return 0 };
        let middle: [i32; 3] = std::array::from_fn(|i| (one[i] + two[i]) / 2);
        let far = |c: [i32; 3]| (0..3).map(|i| (c[i] - middle[i]).pow(2)).sum::<i32>();
        (1..62).filter_map(|id| Some((far(color(id)?), id))).min().map_or(0, |(_, id)| id)
    })
}

/// A second sound, which goes with the first: a mod can only change the one the game is about to play.
struct Also {
    server: bool,
    /// Whose tick it belongs to: regions tick by themselves.
    thread: ThreadId,
    /// Where the block is: a server plays the sounds of a tick at its end, all of them together.
    pos: [i32; 3],
    /// For how many ticks of the server it still waits.
    left: u8,
    /// The first sound, as the block's kind of sound has it.
    first: (Arc<str>, f32, f32),
    second: (Arc<str>, f32, f32),
    cause: BlockSoundCause,
    /// Who hears it from their own game.
    by: Option<u32>,
}

static ALSO: Mutex<Vec<Also>> = Mutex::new(Vec::new());

/// `new` waits for its first sound.
fn waits(new: Also) {
    let mut also = ALSO.lock().unwrap_or_else(|e| e.into_inner());
    // One of the player's own game that was never played. A server's go in `sounds_age`, others may still wait for the end of the tick.
    also.retain(|other| new.server || other.server);
    also.push(new);
}

/// `SoundUtils.isSameSound`: the original's list `sound_event_groups` has stone and glass as one. Breaking isn't in it.
fn same(one: &str, two: &str) -> bool {
    let like_stone = |id: &str| ["step", "place", "hit", "fall"].iter().any(|kind| {
        id.strip_suffix(kind).is_some_and(|start| matches!(start, "minecraft:block.stone." | "minecraft:block.glass."))
    });
    one == two || like_stone(one) && like_stone(two) && one.rsplit('.').next() == two.rsplit('.').next()
}

fn kind(sound: &BlockSoundType, cause: BlockSoundCause) -> &Arc<str> {
    match cause {
        BlockSoundCause::Step => &sound.step,
        BlockSoundCause::Fall => &sound.fall,
        BlockSoundCause::Place => &sound.place,
        BlockSoundCause::Break => &sound.break_sound,
        _ => &sound.hit,
    }
}

/// How the camos sound. An empty one sounds like an empty framed cube.
fn sounds(blocks: &BlockStates<'_>, camos: &[Option<BlockState>]) -> Vec<BlockSoundType> {
    let cube = cube(blocks);
    let known = SOUNDS.read().unwrap_or_else(|e| e.into_inner());
    let of = |state: BlockState| {
        let fluid = known.as_ref().filter(|_| fluid::is_one(state.block())).and_then(|known| known.get(&state.block()).cloned());
        fluid.or_else(|| blocks.sound(state))
    };
    camos.iter().filter_map(|camo| of((*camo).or(cube)?)).collect()
}

/// How every block sounds: where the game asks for the sound of a step, nobody can say it any more.
static SOUNDS: RwLock<Option<HashMap<BlockKey, BlockSoundType>>> = RwLock::new(None);

/// The blocks are known, again perhaps.
pub fn know_sounds(host: &dyn Host) {
    let blocks = host.block_states();
    let state = |block: BlockKey| host.block_state_default(block);
    let _ = GLASS.set(host.block_key("minecraft:tinted_glass").and_then(state));
    fluid::know(host);
    // `FluidCamoContent.getSoundType`: a block of that sound stands in for a fluid.
    let of = |block| Some((block, blocks.sound(state(fluid::sounds_as(|id| host.block_key(id), block))?)?));
    let all = host.block_keys().into_iter().filter_map(of).collect();
    *SOUNDS.write().unwrap_or_else(|e| e.into_inner()) = Some(all);
    for state in tables().blocks.iter().filter_map(|block| state(host.block_key(block.id)?)) {
        // `states::known` needs it once.
        let _ = states::of(&blocks, state);
    }
}

thread_local! {
    /// What is in the block that a click is about to put down: the game asks how that sounds before it is in there.
    static PUTS: Cell<Option<[Option<BlockKey>; 2]>> = const { Cell::new(None) };
}

pub fn puts(camos: Option<[Option<BlockKey>; 2]>) {
    PUTS.set(camos);
}

/// An empty framed cube.
fn cube(metadata: &dyn BlockMetadata) -> Option<BlockState> {
    static CUBE: OnceLock<Option<BlockState>> = OnceLock::new();
    *CUBE.get_or_init(|| {
        let number = tables().number("framedblocks:framed_cube")?;
        states::made(metadata, number, tables().blocks[usize::from(number)].default_state())
    })
}

/// The sound of a step on the frame at `pos`, of a fall, and of putting it down.
pub fn sound(level: &LevelSide<'_>, event: &mut SoundTypeV2Event<'_>) {
    let (server, host): (bool, &dyn LevelHost) = match level {
        LevelSide::Server(host) => (true, *host),
        LevelSide::Client(host) => (false, *host),
    };
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    let Some((number, own)) = states::known(event.state) else { return };
    let block = &tables().blocks[usize::from(number)];
    let cause = event.cause;
    let camos = match PUTS.get().filter(|_| cause == BlockSoundCause::Place) {
        Some(camos) => camos,
        None if server => {
            let data = host.block_entity_data_at(pos).unwrap_or_default();
            ["camo", "camo_two"].map(|half| Some(host.block_state_id(&camo::name(data.get(&half.into())?)?)?.block()))
        }
        None => store::get(pos).map_or([None; 2], |look| [0, 1].map(|half: usize| Some(look.frame.camos[half].as_ref()?.state.block()))),
    };
    // Only putting one down with a camo sounds like the camo.
    if let Some(own) = held::sounds(block).filter(|_| cause != BlockSoundCause::Place || camos[0].is_none()) {
        *event.sound = own;
        return;
    }
    let halves = match cause {
        _ if !block.double() => Half::First,
        BlockSoundCause::Step | BlockSoundCause::Fall => block.top(own),
        // Both halves are heard when it is put down.
        _ => Half::Both,
    };
    let known = SOUNDS.read().unwrap_or_else(|e| e.into_inner());
    let of = |half: usize| {
        let cube = || host.block_state_id("framedblocks:framed_cube").map(|state| state.block());
        known.as_ref()?.get(&camos[half].or_else(cube)?).cloned()
    };
    let (first, second) = match halves {
        Half::Both => (of(0), of(1)),
        Half::Second => (of(1), None),
        _ => (of(0), None),
    };
    let Some(first) = first else { return };
    if let Some(second) = second.filter(|second| !same(kind(&first, cause), kind(second, cause))) {
        let part = |sound: &BlockSoundType| (kind(sound, cause).clone(), sound.volume, sound.pitch);
        waits(Also { server, thread: std::thread::current().id(), pos, left: 2, first: part(&first), second: part(&second), cause, by: event.entity.map(|(entity, _)| entity) });
    }
    *event.sound = first;
}

thread_local! {
    /// The level whose ticks count for the sounds of this thread. A region has only one.
    static COUNTS: Cell<Option<LevelRef>> = const { Cell::new(None) };
}

/// Each tick of a level: a second sound whose first was never played, as when nobody was near, goes.
pub fn sounds_age(level: LevelRef) {
    if COUNTS.get().is_some_and(|counts| counts != level) {
        return;
    }
    COUNTS.set(Some(level));
    let own = std::thread::current().id();
    ALSO.lock().unwrap_or_else(|e| e.into_inner()).retain_mut(|also| {
        also.left -= u8::from(also.server && also.thread == own);
        also.left > 0
    });
}

/// The second sound to play with `sound` at `volume`: its name, volume and pitch, and the entity whose player hears it already.
fn also(server: bool, from: [f64; 3], sound: &str, volume: f32) -> Option<(Arc<str>, f32, f32, Option<u32>)> {
    let mut also = ALSO.lock().unwrap_or_else(|e| e.into_inner());
    // Who steps or falls on a block is right above it.
    let near = |pos: [i32; 3]| (0..3).all(|i| (f64::from(pos[i]) + 0.5 - from[i]).abs() < 2.5);
    let at = also.iter().position(|also| also.server == server && *also.first.0 == *sound && near(also.pos))?;
    let Also { first, second: (name, own, pitch), cause, by, .. } = also.remove(at);
    Some(match cause {
        BlockSoundCause::Place => (name, (own + 1.0) / 2.0, pitch * 0.8, by),
        BlockSoundCause::Fall => (name, own * 0.5, pitch * 0.75, by),
        _ => (name, if first.1 > 0.0 { volume / first.1 * own } else { 0.0 }, pitch, by),
    })
}

/// Plays the second sound when the game plays the first, `sound`.
pub fn play_also(host: HostSide, level: Option<LevelRef>, at: [f64; 3], sound: &Identifier, source: SoundSource, volume: f32) {
    if ALSO.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        return;
    }
    let server = matches!(host, HostSide::Server(_));
    let Some((sound, volume, pitch, by)) = also(server, at, &sound.to_string(), volume) else { return };
    match host {
        HostSide::Client(host) => {
            let play = SoundPlay::at(&sound, source, at).with_volume(volume).with_pitch(pitch);
            let _ = host.play_local_sound(&play, 0);
        }
        HostSide::Server(host) => {
            let Some(level) = level else { return };
            // Who made the sound hears it from their own game.
            let except = by.and_then(|by| host.players().server_players().into_iter().find(|player| player.entity().id() == by));
            level.play_sound_except(host, &sound, at, source, volume, pitch, except);
        }
    }
}

/// What everybody hears when something is put down with `camo` in it: the sound, its volume and its pitch.
pub fn put_down(blocks: &BlockStates<'_>, camo: Option<BlockState>) -> Option<(Arc<str>, f32, f32)> {
    let sound = sounds(blocks, &[camo]).pop()?;
    Some((sound.place, (sound.volume + 1.0) / 2.0, sound.pitch * 0.8))
}

/// What a player hears when the frame at `pos` breaks or is hit: a sound for each half.
pub fn ends(blocks: &BlockStates<'_>, pos: [i32; 3], state: BlockState, cause: BlockSoundCause) -> Option<Vec<(Arc<str>, f32, f32)>> {
    let there = There::new(blocks, state, None, pos)?;
    let own = held::sounds(there.block);
    if own.is_some() && cause != BlockSoundCause::Break {
        return Some(Vec::new());
    }
    let mut all = own.map_or_else(|| sounds(blocks, &there.each()), |own| vec![own]);
    if let [first, second] = &all[..]
        && same(kind(first, cause), kind(second, cause))
    {
        all.pop();
    }
    let of = |sound: BlockSoundType| {
        let (volume, pitch) = match cause {
            BlockSoundCause::Break => ((sound.volume + 1.0) / 2.0, sound.pitch * 0.8),
            _ => ((sound.volume + 1.0) / 8.0, sound.pitch * 0.5),
        };
        (kind(&sound, cause).clone(), volume, pitch)
    };
    Some(all.into_iter().map(of).collect())
}

#[cfg(test)]
#[path = "like_tests.rs"]
mod tests;
