//! What a framed block keeps, in the game: `FramedBlockEntity` and `FramedDoubleBlockEntity` of the original.
use crate::applicator;
use crate::banner;
use crate::bent;
use crate::blueprint;
use crate::camo::{self, Camo};
use crate::carried;
use crate::draw::{exact, store};
use crate::cut::Dir;
use crate::chest;
use crate::fluid;
use crate::giving;
use crate::halves::{self, Click};
use crate::held;
use crate::insides::{self, Inside};
use crate::frame::{self, Frame, Special};
use crate::like;
use crate::place;
use crate::potted;
use crate::rails;
use crate::saw_window;
use crate::settings;
use crate::sign::{self, Form};
use crate::states;
use crate::structures;
use crate::tools;
use crate::tables::{Block, State, tables};
use crate::tank;

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, RwLock};

use mod_api::{
    AnalogOutputEvent, ShouldDisplayFluidOverlayEvent,
    BlockEntityCollectComponentsEvent, CloneItemStackEvent,
    BlockClick, BlockHit, BlockEntityDataReceivedEvent, BlockEntityEvent, BlockEntityOnLoadEvent, BlockEntityPart, BlockEntityShapes, BlockEntityUpdateTagEvent, BlockKey, BlockMetadata, BlockPart,
    BlockState, BlockUpdateFlags, ClientHost, Compound, EquipmentSlot, Hand, Host, HostBlockStates, HostSide, Identifier,
    InteractionResult, ItemStack, LevelHost, LevelRef, LevelSide, RightClickBlockEvent, TriState, LightEmissionEvent, OnChunkUnloadedEvent, PlayerRef, Registrar, ServerHost, SetPlacedByEvent, StateForPlacementEvent, UseItemOnEvent, UseWithoutItemEvent, CanSurviveEvent, LevelTicksHost, MirrorEvent, RotateEvent, StructureMirror, StructureRotation, UpdateShapeEvent, WorldgenHost, BlockPos, BlockSoundCause, CanEntityDestroyEvent, HasAnalogOutputEvent, ExplosionResistanceEvent, Flow, FrictionEvent, LoopContext, LoopSide, MapColorEvent, PlayBreakSoundEvent, PlayHitSoundEvent, SoundPlay, SoundSource, SoundTypeV2Event, Text,
    Tag,
};

/// The blocks that keep the same kind of thing, by the first of them, which the kind is named after. Any other block with an entity
/// of its own has a kind of its own.
const TOGETHER: [(&str, &[&str]); 11] = [
    ("framed_double_threeway_corner", &["framed_double_prism_corner"]),
    ("framed_adj_double_slab", &["framed_adj_double_panel"]),
    ("framed_adj_double_copycat_slab", &["framed_adj_double_copycat_panel"]),
    ("framed_door", &["framed_iron_door"]),
    ("framed_sign", &["framed_wall_sign"]),
    ("framed_hanging_sign", &["framed_wall_hanging_sign"]),
    (
        "framed_fancy_rail_slope",
        &["framed_fancy_powered_rail_slope", "framed_fancy_detector_rail_slope", "framed_fancy_activator_rail_slope"],
    ),
    ("framed_flat_elev_double_slope_slab_corner", &["framed_flat_elev_inner_double_slope_slab_corner"]),
    ("framed_flat_ext_double_slope_panel_corner", &["framed_flat_ext_inner_double_slope_panel_corner"]),
    ("framed_item_frame", &["framed_glowing_item_frame"]),
    ("framed_banner", &["framed_wall_banner"]),
];

fn path(id: &str) -> &str {
    id.split_once(':').map_or(id, |(_, path)| path)
}

/// The name of what `block` keeps its things in.
fn kind(block: &Block) -> &'static str {
    if !block.special_entity() {
        return if block.double() { "framed_double_tile" } else { "framed_tile" };
    }
    let own = path(block.id);
    TOGETHER.iter().find(|(_, others)| others.contains(&own)).map_or(own, |(first, _)| first)
}

pub fn register(registrar: &mut dyn Registrar) {
    let mut kinds: Vec<(&str, Vec<&str>)> = Vec::new();
    for block in tables().blocks.iter().filter(|block| ![saw_window::SAW, saw_window::POWERED].contains(&block.id)) {
        let name = kind(block);
        match kinds.iter_mut().find(|(known, _)| *known == name) {
            Some((_, blocks)) => blocks.push(block.id),
            None => kinds.push((name, vec![block.id])),
        }
    }
    for (name, blocks) in kinds {
        let kind = registrar.block_entity_type(name).blocks(&blocks).transform(structures::turned).build();
        registrar.block_entity_part(&kind, Framed).expect("the mod's own block entity");
        if name == "framed_item_frame" {
            registrar.block_entity_part(&kind, held::Hangs).expect("the mod's own block entity");
        }
        if sign::hanging(&format!("{}:{name}", crate::ID)).is_some() {
            registrar.block_entity_part(&kind, sign::Letters).expect("the mod's own block entity");
        }
        match name {
            "framed_chest" => registrar.block_entity_part(&kind, chest::Lid).expect("the mod's own block entity"),
            "framed_banner" => registrar.block_entity_part(&kind, banner::Cloth).expect("the mod's own block entity"),
            "framed_shelf" => registrar.block_entity_part(&kind, insides::Lies).expect("the mod's own block entity"),
            "framed_hopper" => registrar.block_entity_part(&kind, insides::Pushes).expect("the mod's own block entity"),
            "framed_tank" => registrar.block_entity_part(&kind, tank::Contents).expect("the mod's own block entity"),
            _ => {}
        }
    }
    chest::register(registrar);
    insides::register(registrar);
}

/// The block at `state` and its state in the original.
pub fn block_of(host: &dyn Host, state: BlockState) -> Option<(&'static Block, State)> {
    let (number, state) = states::of(&host.block_states(), state)?;
    Some((&tables().blocks[usize::from(number)], state))
}

/// The light the block inside `camo` gives.
fn camo_light(host: &dyn Host, camo: &Option<Camo>) -> u8 {
    camo.as_ref().and_then(|camo| host.block_states().light_emission(camo.state)).unwrap_or(0)
}

/// `FramedBlockEntity.getLightValue`.
fn light(host: &dyn Host, frame: &Frame) -> u8 {
    let dust = if frame.glowing { settings::server().glowstone_light } else { 0 };
    frame.camos.iter().map(|camo| camo_light(host, camo)).fold(dust, u8::max)
}

/// `CamoContainerFactory.validateCamo`: a saved block that can't be in a frame (any more) is left out. The original asks that when the
/// frame at `at` is loaded, and not of what came out of an item since.
fn kept(host: &dyn Host, at: (LevelRef, [i32; 3]), mut frame: Frame) -> Frame {
    let mut known = None;
    for (half, camo) in frame.camos.iter_mut().enumerate() {
        let fits = |camo: &Camo| {
            if let Some(id) = camo.fluid() {
                return fluid::allowed(host, &id);
            }
            states::number(camo.state.block()).is_none()
                && match camo::kind(&camo.kind) {
                    Some(kind) => kind.valid_saved(host, camo),
                    None => refused(host, camo.state).is_none(),
                }
        };
        *camo = camo.take().filter(|camo| {
            fits(camo) || known.get_or_insert_with(|| like::frame_at(at.0.dimension_id(), at.1)).as_ref().is_some_and(|known| known.camos[half].as_ref() == Some(camo))
        }).map(|mut camo| {
            if camo.fluid().is_some() {
                return camo;
            }
            camo.data = camo::kind(&camo.kind).map_or_else(Compound::new, |kind| kind.kept(camo.data));
            camo
        });
    }
    frame
}

/// What is saved with some frames beside what [`Frame::save`] writes: by the game itself, and for things, a fluid or a text in them. The
/// rest is thrown away, as Java does with what a block entity doesn't read.
const BESIDE: [&str; 19] = [
    "id", "x", "y", "z", "components", "Items", "LootTable", "LootTableSeed", "TransferCooldown", insides::LAST, "align_items_to_bottom", "front_text",
    "back_text", "is_waxed", "allow_op_features", tank::FLUID, "NeoForgeData", "neoforge:attachments", "horizon:shapes",
];

/// Whether `name` is one of `all`, without making a text of any.
pub fn is_one_of(name: &[u16], all: &[&str]) -> bool {
    all.iter().any(|one| one.len() == name.len() && one.encode_utf16().eq(name.iter().copied()))
}

/// A framed block a server plays with.
pub struct Placed {
    pub level: LevelRef,
    pub pos: [i32; 3],
    state: BlockState,
    pub block: &'static Block,
    pub own: State,
    pub frame: Frame,
}

impl Placed {
    pub fn at(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> Option<Self> {
        Self::with(host, level, pos, |block| {
            Some(kept(host, (level, pos), Frame::of(host, Some(block.id), &host.block_entity(level, pos)?.data(host)?).halves(block.double())))
        })
    }

    /// The block at `pos` with what `frame` says is in it.
    fn with(host: &dyn Host, level: LevelRef, pos: [i32; 3], frame: impl FnOnce(&Block) -> Option<Frame>) -> Option<Self> {
        let state = level.block_state(host, pos)?;
        // The powered saw is no frame, and throws away what it doesn't know at its next tick.
        let (block, own) = block_of(host, state).filter(|(block, _)| !block.id.ends_with("framing_saw"))?;
        Some(Self { level, pos, state, block, own, frame: frame(block)? })
    }

    pub fn state(&self) -> BlockState {
        self.state
    }

    /// Changes what the frame keeps: saved, sent, lit and shown.
    pub fn change(&mut self, host: &mut dyn ServerHost, change: impl FnOnce(&mut Frame)) {
        let before = (light(host, &self.frame), self.frame.clone());
        change(&mut self.frame);
        if self.frame == before.1 {
            return;
        }
        self.save(host);
        if light(host, &self.frame) != before.0 {
            self.level.check_light(host, self.pos);
        }
        self.update_state(host);
    }

    /// Another state of the same block, which everything around hears of. What it keeps stays.
    pub fn set_state(&mut self, host: &mut dyn ServerHost, own: State) {
        let mut state = self.state;
        {
            let blocks = host.block_states();
            for at in 0..self.block.properties.len() {
                if self.block.value(own, at) != self.block.value(self.own, at) {
                    let name = self.block.properties[at].name;
                    state = state.with(&blocks, name, self.block.get(own, name).unwrap_or_default()).unwrap_or(state);
                }
            }
        }
        if let Err(error) = self.level.set_block(host, self.pos, state, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS) {
            say!("[{}] couldn't change a frame's state: {error:?}", crate::ID);
            return;
        }
        (self.state, self.own) = (state, own);
        like::keep(&host.block_states(), self.level.dimension_id(), self.pos, state, &self.frame, host.block_entity(self.level, self.pos));
        self.publish(host);
    }

    /// Another framed block in its place, with the same things in it: `BlockUtils.wrapInStateCopy`.
    pub fn become_other(&mut self, host: &mut dyn ServerHost, id: &str, own: State) {
        let state = tables().number(id).and_then(|number| states::made(&host.block_states(), number, own));
        let Some(state) = state else { return };
        if self.level.set_block(host, self.pos, state, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS).is_err() {
            return;
        }
        if let Some(mut placed) = Self::at(host, self.level, self.pos) {
            let special = placed.frame.special.clone();
            placed.change(host, |new| *new = Frame { special, ..self.frame.clone() });
            *self = placed;
        }
    }

    /// What was put into the block by [`telling`] is known to everything that asks what a frame looks like.
    pub fn settle(&self, host: &mut dyn ServerHost) {
        self.light_again(host);
        like::keep(&host.block_states(), self.level.dimension_id(), self.pos, self.state, &self.frame, host.block_entity(self.level, self.pos));
        self.publish(host);
    }

    /// The game asks how light a block is when its state changes, not when only what is in it is another thing. Has to be called before the
    /// new frame is known.
    fn light_again(&self, host: &mut dyn ServerHost) {
        let before = like::frame_at(self.level.dimension_id(), self.pos);
        if before.is_some_and(|before| light(host, &before) != light(host, &self.frame)) {
            self.level.check_light(host, self.pos);
        }
    }

    /// Writes what the frame keeps, when that isn't what is saved.
    fn save(&self, host: &mut dyn ServerHost) {
        if let Some(entity) = host.block_entity(self.level, self.pos)
            && let mut data = entity.data(host).unwrap_or_default()
            && self.complete(host, &mut data)
            && let Err(error) = entity.replace_data(host, data)
        {
            say!("[{}] couldn't save a frame: {error:?}", crate::ID);
        }
        // Asked again: with other data the game takes it for a new one.
        let entity = host.block_entity(self.level, self.pos);
        like::keep(&host.block_states(), self.level.dimension_id(), self.pos, self.state, &self.frame, entity);
    }

    /// Puts what the frame keeps in `data`. Says whether that changed anything.
    fn complete(&self, host: &dyn Host, data: &mut Compound) -> bool {
        let is_sign = Form::of(self.block, self.own).is_some();
        let before = is_sign.then(|| data.clone());
        let mut kept = self.frame.save(&host.block_states(), self.block.double());
        if insides::keeps_last(self.block) && !data.contains_key(&insides::LAST.into()) {
            kept.insert(insides::LAST.into(), Tag::Int(-1));
        }
        let gone = [("overlay", self.frame.overlay.is_none()), ("camo_two", !self.block.double())]
            .into_iter()
            .fold(false, |gone, (name, none)| none && data.remove(&name.into()).is_some() || gone);
        let all = data.len();
        let named = matches!(self.block.id, chest::CHEST | chest::STORAGE | "framedblocks:framed_hopper");
        // `BaseContainerBlockEntity`: only the hopper is one.
        let locked = self.block.id == "framedblocks:framed_hopper";
        data.retain(|name, _| {
            kept.contains_key(name) || is_one_of(&name.0, &BESIDE) || named && is_one_of(&name.0, &["CustomName"]) || locked && is_one_of(&name.0, &["lock"])
        });
        kept.retain(|name, value| data.get(name) != Some(value));
        let mut changed = gone || data.len() != all || !kept.is_empty();
        data.extend(kept);
        if is_sign {
            sign::complete(data);
            changed = before.as_ref() != Some(&*data);
        }
        changed
    }

    /// `updateDynamicStates`: the state says what the game asks of a block without looking at what it keeps.
    fn update_state(&mut self, host: &mut dyn ServerHost) {
        let truth = |on: bool| if on { "true" } else { "false" };
        let blocks = host.block_states();
        let camos = &self.frame.camos[..if self.block.double() { 2 } else { 1 }];
        let all = |fact: &dyn Fn(BlockState) -> Option<bool>| {
            camos.iter().all(|camo| camo.as_ref().is_some_and(|camo| fact(camo.state) == Some(true)))
        };
        // `FramedFancyRailSlopeBlockEntity.isCamoSolid`: the rails on a slope don't count.
        let solid = if halves::is_fancy_rail(self.block) {
            camos[0].as_ref().is_some_and(|camo| blocks.is_solid_render(camo.state) == Some(true))
        } else {
            all(&|state| blocks.is_solid_render(state))
        };
        let solid = solid && !self.frame.intangible;
        let passes = all(&|state| if fluid::is_one(state.block()) { Some(true) } else { blocks.propagates_skylight_down(state) });
        let glows = light(host, &self.frame) > 0;
        let mut wanted = Vec::new();
        if self.block.occludes() {
            wanted.push(("solid", truth(solid)));
        }
        wanted.push(("glowing", truth(glows)));
        wanted.push(("propagates_skylight", truth(passes)));
        let mut state = self.state;
        for (name, value) in wanted {
            if self.block.property(name).is_some()
                && let Ok(changed) = state.with(&blocks, name, value)
            {
                state = changed;
            }
        }
        if state != self.state {
            let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
            if let Err(error) = self.level.set_block(host, self.pos, state, flags) {
                say!("[{}] couldn't change a frame's state: {error:?}", crate::ID);
            }
            self.state = state;
        }
        self.publish(host);
    }

    /// A block that is hammered into shape tells the game its shape, and one that is walked through that it has none.
    pub fn publish(&self, host: &mut dyn ServerHost) {
        if self.frame.is_passed(self.block) {
            self.shape(host, Some(BlockEntityShapes::new(Vec::new(), Vec::new())));
            return;
        }
        if !bent::is_bent(self.block) {
            if self.block.can_be_intangible() {
                self.shape(host, None);
            }
            return;
        }
        let Some((number, own)) = states::of(&host.block_states(), self.state) else { return };
        let shapes = bent::of(&self.frame.special, (number, own), false).map(|bent| {
            let boxes = bent::boxes(bent);
            BlockEntityShapes::new(boxes.clone(), boxes)
        });
        self.shape(host, shapes);
    }

    fn shape(&self, host: &mut dyn ServerHost, shapes: Option<BlockEntityShapes>) {
        if let Some(entity) = host.block_entity(self.level, self.pos)
            && let Err(error) = entity.set_shapes(host, shapes)
        {
            say!("[{}] couldn't give a block its shape: {error:?}", crate::ID);
        }
    }

    /// `hitSecondary`: whether the second half of a double block was clicked.
    pub fn second_hit(&self, host: &dyn Host, player: PlayerRef, hit: &BlockHit) -> bool {
        let (Some(look), Some(eye)) = (player.entity().view_vector(host), player.entity().eye_position(host)) else { return false };
        let height = if let Special::Halved(height) = self.frame.special { height } else { 0 };
        let side = Dir::ALL.into_iter().find(|dir| dir.normal() == hit.face).unwrap_or(Dir::Up);
        halves::second(self.block, self.own, height, &Click { pos: self.pos, side, hit: hit.point, eye, look })
    }

    /// `FramedBlockEntity.handleInteraction`: what a click does, without doing it. A player's own game asks this too, so that the arm
    /// swings at once.
    fn decide(&self, host: &dyn Host, player: PlayerRef, hand: Hand, stack: &ItemStack, second: bool) -> Option<Act> {
        if let Some(tool) = tools::used(host, (self.block, self.own), player, hand == Hand::Main, stack) {
            return Some(if tool == tools::Use::Fails { Act::Nothing(InteractionResult::Fail) } else { Act::Tool(tool) });
        }
        let half = usize::from(second);
        let camo = self.frame.camos[half].as_ref();
        let sneaks = player.entity().is_shift_key_down(host).unwrap_or(false);
        if let Some(camo) = camo {
            if camo.fluid().is_some() {
                if fluid::holds_fluids(host, stack) {
                    let may = fluid::may_drain(host, stack, camo, takes_camo(host, player));
                    return Some(if may { Act::Drain } else { Act::Nothing(InteractionResult::Consume) });
                }
                if !sneaks && configures(host, stack) {
                    return camo.flowing_on().map(Act::Camo);
                }
            } else if removes(host, stack) {
                return Some(Act::Clear);
            }
            if camo.fluid().is_none() && !sneaks && configures(host, stack) {
                return Some(turned(host, camo.state).map_or(Act::Nothing(InteractionResult::Fail), |state| Act::Camo(Camo { state, ..camo.clone() })));
            }
        } else if is(host, stack, applicator::APPLICATOR) {
            let from = applicator::ready(host, stack).and_then(|camo| maker(host, &camo)).filter(|from| fits(host, from));
            return Some(from.map_or(Act::Nothing(InteractionResult::Fail), Act::Apply));
        } else if is_ours(host, stack) {
            // One of this mod's own blocks can hold a fluid too, but isn't kept as one.
        } else if camo::kind_for(host, stack).is_none() && fluid::holds_fluids(host, stack) {
            return Some(if fluid::may_fill(host, stack) { Act::Fill } else { Act::Nothing(InteractionResult::Consume) });
        } else if let Some(from) = maker(host, stack) {
            return Some(if fits(host, &from) { Act::Put(from) } else { Act::Nothing(InteractionResult::Consume) });
        }
        if let Some(act) = self.modifier(host, stack, sneaks) {
            return Some(act);
        }
        let camo = camo?;
        camo::kind(&camo.kind)?.clicked(host, player, hand, stack, camo).map(Act::Camo)
    }

    /// Does what [`decide`](Self::decide) says.
    fn act(&mut self, host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, stack: &ItemStack, second: bool, act: Act) -> InteractionResult {
        let half = usize::from(second);
        match act {
            Act::Nothing(result) => return result,
            Act::Tool(tool) => tools::act(host, self, player, tool),
            Act::Clear => {
                if gives_back(host, player)
                    && let Some(camo) = &self.frame.camos[half]
                {
                    give_back(host, player, hand, camo);
                }
                self.change(host, |frame| frame.camos[half] = None);
            }
            Act::Fill => {
                let takes = takes_camo(host, player);
                let Some(camo) = fluid::fill(host, player, hand, takes) else { return InteractionResult::Consume };
                self.change(host, |frame| frame.camos[half] = Some(camo));
            }
            Act::Drain => {
                let gives = takes_camo(host, player);
                let gone = self.frame.camos[half].as_ref().is_some_and(|camo| fluid::drain(host, player, hand, camo, gives));
                if !gone {
                    return InteractionResult::Consume;
                }
                self.change(host, |frame| frame.camos[half] = None);
            }
            Act::Camo(camo) => self.change(host, |frame| frame.camos[half] = Some(camo)),
            Act::Put(from) => {
                let camo = from.make(host, player);
                if takes_camo(host, player) {
                    take_one(host, player, hand, stack);
                }
                self.change(host, |frame| frame.camos[half] = Some(camo));
            }
            Act::Apply(from) => {
                let bucket = from.fluid.is_some();
                let camo = from.make(host, player);
                let mut frame = self.frame.clone();
                frame.camos[half] = Some(camo);
                let took = takes_camo(host, player);
                let left = applicator::used(host, player, stack, took, |chosen| {
                    let mut put = [false; 4];
                    for ((modifier, chosen), put) in MODIFIERS.iter().zip(chosen).zip(&mut put) {
                        *put = chosen && !(modifier.on)(&frame) && self.takes(modifier);
                        if *put {
                            (modifier.put)(&mut frame, true);
                        }
                    }
                    put
                });
                if let Some(living) = host.living(player.entity())
                    && let Err(error) = living.set_hand_item(host, hand, Some(left))
                {
                    say!("[{}] couldn't change a camo applicator: {error:?}", crate::ID);
                }
                if bucket && took {
                    give(host, player, "minecraft:bucket");
                }
                self.change(host, |now| *now = frame);
            }
            Act::Add(modifier) => {
                take_one(host, player, hand, stack);
                self.change(host, |frame| (modifier.put)(frame, true));
            }
            Act::Take(modifier) => {
                self.change(host, |frame| (modifier.put)(frame, false));
                give(host, player, modifier.item);
                if modifier.item == REINFORCEMENT && !player.is_creative(host).unwrap_or(false) {
                    wear(host, player, hand);
                }
            }
        }
        InteractionResult::Success
    }

    /// Whether the block can have it at all.
    fn takes(&self, modifier: &Modifier) -> bool {
        modifier.item != PHANTOM || settings::server().intangibility && self.block.can_be_intangible()
    }

    /// The four things that can be put on a frame, and taken off again: the original's `FrameModifier`.
    fn modifier(&self, host: &dyn Host, stack: &ItemStack, sneaks: bool) -> Option<Act> {
        let puts = |modifier: &&Modifier| {
            !(modifier.on)(&self.frame)
                && modifier.is(host, stack)
                && self.takes(modifier)
        };
        let takes = |modifier: &&Modifier| {
            (modifier.on)(&self.frame) && (modifier.off)(host, stack) && (modifier.item != PHANTOM || sneaks)
        };
        MODIFIERS.iter().find(puts).map(Act::Add).or_else(|| MODIFIERS.iter().find(takes).map(Act::Take))
    }
}

/// What a click on a frame does.
enum Act {
    /// Another block inside, or the same one turned or coloured.
    Camo(Camo),
    Put(Maker),
    /// The same from a camo applicator.
    Apply(Maker),
    Clear,
    /// The fluid in what the player holds goes in, or out again.
    Fill,
    Drain,
    /// The key or a wrench.
    Tool(tools::Use),
    Add(&'static Modifier),
    Take(&'static Modifier),
    /// The click ends here, and nothing changes.
    Nothing(InteractionResult),
}

impl Act {
    /// `!InteractionResult.consumesAction()`.
    fn fails(&self) -> bool {
        matches!(self, Self::Nothing(InteractionResult::Fail | InteractionResult::Pass | InteractionResult::TryWithEmptyHand))
    }
}

/// `BlockCamoRotator`: the block's next direction or axis, or a lamp turned on or off.
pub fn turned(host: &dyn Host, state: BlockState) -> Option<BlockState> {
    let blocks = host.block_states();
    let lamp = host.block_key("minecraft:redstone_lamp") == Some(state.block());
    let mut properties = blocks.definition(state.block())?;
    properties.sort_by(|a, b| a.name.cmp(&b.name));
    let turns = |values: &[String], of: &[&str]| values.iter().all(|value| of.contains(&&**value));
    let property = properties.iter().find(|property| {
        let values = &property.values;
        if lamp {
            return property.name == "lit";
        }
        turns(values, &["x", "y", "z"]) || turns(values, &["north", "east", "south", "west", "up", "down"])
    })?;
    let now = state.property(&blocks, &property.name).ok()??;
    let at = property.values.iter().position(|value| *value == now)?;
    state.with(&blocks, &property.name, &property.values[(at + 1) % property.values.len()]).ok()
}

/// `Utils.isConfigurationTool`.
fn configures(host: &dyn Host, stack: &ItemStack) -> bool {
    is(host, stack, SCREWDRIVER)
}

/// `FramedBlockEntity.tryApplyCamoImmediately`: a frame that was just put down takes what is in the other hand.
fn from_left_hand(host: &mut dyn ServerHost, level: LevelRef, player: PlayerRef, pos: [i32; 3]) {
    let Some(stack) = host.living(player.entity()).and_then(|living| living.hand_item(host, Hand::Off)) else { return };
    let Some(mut placed) = Placed::at(host, level, pos) else { return };
    // A block goes only in a frame with one half; what isn't a block may be something to put on it.
    let act = if is(host, &stack, applicator::APPLICATOR) {
        applicator::ready(host, &stack).and_then(|camo| maker(host, &camo)).filter(|from| fits(host, from)).map(Act::Apply)
    } else if makes_camo(host, &stack) {
        if placed.block.double() || placed.frame.camos[0].is_some() {
            return;
        }
        placed.decide(host, player, Hand::Off, &stack, false)
    } else {
        placed.modifier(host, &stack, false).filter(|act| matches!(act, Act::Add(_)))
    };
    if let Some(act) = act {
        placed.act(host, player, Hand::Off, &stack, false, act);
    }
}

fn hits(host: &dyn Host, player: PlayerRef, pos: [i32; 3]) -> Option<(Placed, tools::Hit)> {
    let placed = Placed::at(host, player.entity().level(host)?, pos)?;
    let stack = host.living(player.entity())?.hand_item(host, Hand::Main);
    let hit = tools::hits(host, &placed, player, stack.as_ref())?;
    Some((placed, hit))
}

/// A player hits the block at `pos`. Says whether a tool did something to it, so that it isn't dug.
pub fn left_click(host: &mut dyn ServerHost, player: PlayerRef, pos: [i32; 3]) -> bool {
    let Some((mut placed, hit)) = hits(host, player, pos) else { return passed(host, player, pos) };
    tools::hit(host, &mut placed, player, hit);
    true
}

/// A frame that is walked through can't be dug either (`EventHandler.onBlockLeftClick`).
fn passed(host: &dyn Host, player: PlayerRef, pos: [i32; 3]) -> bool {
    settings::server().intangibility
        && player.entity().level(host).and_then(|level| Placed::at(host, level, pos)).is_some_and(|placed| placed.frame.is_passed(placed.block))
}

/// The frames that still have to hear that the setting for walking through them changed: their level and place.
static UNTOLD: Mutex<Vec<(&'static str, [i32; 3])>> = Mutex::new(Vec::new());

/// The setting for it changed: the frames that this is about hear of it in their next tick. Whatever is loaded later looks by itself.
pub fn settings_changed() {
    let all = like::intangible();
    *UNTOLD.lock().unwrap_or_else(|e| e.into_inner()) = all;
}

/// Every tick of a level, or of the region that has a part of it. Another region's frames have no state here: that region tells them.
pub fn on_level(host: &mut dyn ServerHost, level: LevelRef) {
    let id = level.dimension_id();
    let waiting: Vec<_> = UNTOLD.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(at, _)| *at == id).map(|(_, pos)| *pos).collect();
    let mut told = HashSet::new();
    for pos in waiting {
        if let Some(placed) = Placed::at(host, level, pos) {
            placed.publish(host);
            told.insert(pos);
        } else if like::frame_at(id, pos).is_none() {
            told.insert(pos);
        }
    }
    if !told.is_empty() {
        UNTOLD.lock().unwrap_or_else(|e| e.into_inner()).retain(|(at, pos)| *at != id || !told.contains(pos));
    }
}

/// `FramedBlockEntity.isIntangible` for a player with `stack` in the main hand: with one of these a frame that is walked through can be
/// pointed at. The second answer is for one with a fluid in it.
pub fn shows_passed(host: &dyn Host, stack: &ItemStack) -> [bool; 2] {
    let any = in_tag(host, stack, "framedblocks:disable_intangible")
        || tools::turns(host, stack)
        || configures(host, stack)
        || is(host, stack, crate::applicator::APPLICATOR);
    [any || removes(host, stack), any || fluid::holds_fluids(host, stack)]
}

/// The same for a player's own game, which doesn't show the block being dug then.
pub fn left_click_does(host: &dyn Host, player: PlayerRef, pos: [i32; 3]) -> bool {
    hits(host, player, pos).is_some() || passed(host, player, pos)
}

/// Whether a click with a sneaking player's tool, or with a brush, is for the block.
pub fn right_click(host: &dyn Host, event: &mut RightClickBlockEvent<'_>) {
    if blueprint::is_really_pasting() {
        *event.use_block = TriState::False;
        return;
    }
    let Some(player) = host.player(event.click.player) else { return };
    if *event.use_block == TriState::Default
        && player.entity().is_shift_key_down(host) == Some(true)
        && tools::sneaks_past(host, player)
    {
        *event.use_block = TriState::True;
    }
    let framed = || player.entity().level(host).and_then(|level| level.block_state(host, event.click.pos)).and_then(|state| block_of(host, state));
    if event.click.stack.is_some_and(|stack| is(host, stack, "minecraft:brush")) && framed().is_some() {
        (*event.use_block, *event.use_item) = (TriState::True, TriState::False);
    }
}

/// What a click does in the clicking player's own game: the hand swings, or not. `None`: the click goes on as usual.
pub fn predict(host: &dyn Host, click: &BlockClick<'_>) -> Option<InteractionResult> {
    if blueprint::is_pasting() {
        return None;
    }
    let player = host.player(click.player)?;
    let placed = Placed::at(host, player.entity().level(host)?, click.pos)?;
    if click.stack.is_some_and(|stack| rails::laid(placed.block, placed.own, click.hit.face, &stack.item().id(host)).is_some()) {
        return Some(InteractionResult::Success);
    }
    let second = placed.second_hit(host, player, &click.hit);
    if held::is_item_frame(placed.block) {
        let act = click.stack.and_then(|stack| placed.decide(host, player, click.hand, stack, second)).filter(|act| !act.fails());
        return Some(match act {
            Some(Act::Nothing(result)) => result,
            Some(_) => InteractionResult::Success,
            None => held::answer(&placed, click.stack),
        });
    }
    let act = click.stack.and_then(|stack| placed.decide(host, player, click.hand, stack, second));
    if potted::is_pot(placed.block) && act.as_ref().is_none_or(|act| act.fails() || matches!(act, Act::Nothing(InteractionResult::Consume))) {
        return Some(potted::answer(host, &placed, click.stack));
    }
    Some(match act? {
        Act::Nothing(result) => goes_on(placed.block, result),
        _ => InteractionResult::Success,
    })
}

/// `FramedButtonBlock.useItemOn`, `FramedLeverBlock.useItemOn`: a click that failed on the frame still presses the button or turns the lever.
fn goes_on(block: &Block, result: InteractionResult) -> InteractionResult {
    if result == InteractionResult::Fail && (block.id.ends_with("_button") || block.id.ends_with("_lever")) { InteractionResult::TryWithEmptyHand } else { result }
}

/// What a player reads when the block they hold can't go in a frame: `AbstractBlockCamoContainerFactory.isValidBlock`.
pub fn says_no(host: &dyn Host, click: &BlockClick<'_>, result: InteractionResult) -> Option<Text> {
    let from = click.stack.filter(|_| result == InteractionResult::Consume).and_then(|stack| maker(host, stack))?;
    let why = refused(host, from.state).filter(|_| from.kind.is_none() && from.fluid.is_none())?;
    let (word, from) = match why {
        Refused::Blacklisted => ("blacklisted", DEFAULT),
        Refused::KeepsThings => ("block_entity", DEFAULT),
        Refused::NotSolid => ("non_solid", DETAILED),
    };
    (settings::get(settings::Set::Messages) >= from).then(|| Text::translate(format!("msg.framedblocks.camo.{word}"), vec![]))
}

/// The places among the words of `camoMessageVerbosity`.
const DEFAULT: i32 = 1;
const DETAILED: i32 = 2;

const GLOWSTONE: &str = "minecraft:glowstone_dust";
const PHANTOM: &str = "framedblocks:phantom_paste";
const REINFORCEMENT: &str = "framedblocks:framed_reinforcement";

#[derive(Clone, Copy)]
pub struct Modifier {
    pub on: fn(&Frame) -> bool,
    put: fn(&mut Frame, bool),
    /// What puts it on, and what comes back.
    pub item: &'static str,
    /// Whether the held item takes it off.
    off: fn(&dyn Host, &ItemStack) -> bool,
}

impl Modifier {
    /// Whether `stack` puts it on.
    fn is(&self, host: &dyn Host, stack: &ItemStack) -> bool {
        is(host, stack, self.item) || self.item == GLOWSTONE && in_tag(host, stack, "c:dusts/glowstone")
    }
}

pub const MODIFIERS: [Modifier; 4] = [
    Modifier {
        on: |frame| frame.glowing,
        put: |frame, on| frame.glowing = on,
        item: GLOWSTONE,
        off: |host, stack| is(host, stack, "minecraft:brush"),
    },
    Modifier { on: |frame| frame.intangible, put: |frame, on| frame.intangible = on, item: PHANTOM, off: |host, stack| is(host, stack, SCREWDRIVER) },
    Modifier {
        on: |frame| frame.reinforced,
        put: |frame, on| frame.reinforced = on,
        item: REINFORCEMENT,
        off: |host, stack| {
            let obsidian = host.block_key("minecraft:obsidian").and_then(|block| host.block_state_default(block));
            obsidian.and_then(|state| host.block_states().is_correct_tool_for_drops(state, stack)) == Some(true)
        },
    },
    Modifier {
        on: |frame| frame.emissive,
        put: |frame, on| frame.emissive = on,
        item: "framedblocks:glow_paste",
        off: |host, stack| in_tag(host, stack, "minecraft:axes"),
    },
];

const SCREWDRIVER: &str = "framedblocks:framed_screwdriver";

pub fn is(host: &dyn Host, stack: &ItemStack, item: &str) -> bool {
    Identifier::parse(item).ok().and_then(|id| host.item_key(&id)) == Some(stack.item())
}

pub fn in_tag(host: &dyn Host, stack: &ItemStack, tag: &str) -> bool {
    let tag = Identifier::parse(tag).ok().and_then(|tag| host.tags().key(&tag));
    tag.is_some_and(|tag| host.tags().is_in_tag(stack.item(), tag) == Some(true))
}

/// The blocks in a tag.
pub fn tagged(host: &dyn Host, tag: &str) -> Vec<BlockKey> {
    let tag = Identifier::parse(tag).ok().and_then(|tag| host.tags().key(&tag));
    tag.and_then(|tag| host.tags().blocks(tag)).unwrap_or_default()
}

/// The tags of blocks that are asked for while a world runs.
const TAGS: [&str; 6] = [
    "framedblocks:blacklisted", "framedblocks:blockentity_whitelisted", "framedblocks:frameable", "minecraft:fences", "minecraft:walls",
    "minecraft:blocks_motion_no_leaves",
];

/// What is in them. A region that ticks by itself knows no tags at all when it's asked for one block (Horizon fbf1ec3).
static TAGGED: RwLock<Option<HashMap<&'static str, HashSet<BlockKey>>>> = RwLock::new(None);

/// The tags are read, again perhaps.
pub fn know_tags(host: &dyn Host) {
    let all = TAGS.map(|tag| (tag, tagged(host, tag).into_iter().collect())).into();
    *TAGGED.write().unwrap_or_else(|e| e.into_inner()) = Some(all);
}

/// Whether `block` is in one of [`TAGS`]. `None` before anybody read them.
pub fn block_in_tag(block: BlockKey, tag: &str) -> Option<bool> {
    Some(TAGGED.read().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(tag)?.contains(&block))
}

/// `CamoContainerFactories.isValidRemovalTool`, for a block.
fn removes(host: &dyn Host, stack: &ItemStack) -> bool {
    is(host, stack, tools::HAMMER)
}

/// What `stack` can put in a frame.
struct Maker {
    state: BlockState,
    /// The fluid from a bucket, whole.
    fluid: Option<Camo>,
    kind: Option<std::sync::Arc<dyn camo::CamoKind>>,
}

impl Maker {
    fn make(self, host: &mut dyn ServerHost, player: PlayerRef) -> Camo {
        if let Some(fluid) = self.fluid {
            return fluid;
        }
        let mut camo = Camo::block(self.state);
        if let Some(kind) = self.kind {
            camo.kind = kind.id().into();
            camo = kind.made(host, player, camo);
        }
        camo
    }
}

fn fits(host: &dyn Host, from: &Maker) -> bool {
    match &from.kind {
        _ if from.fluid.is_some() => true,
        Some(kind) => kind.valid(host, from.state),
        None => refused(host, from.state).is_none(),
    }
}

fn takes_camo(host: &dyn Host, player: PlayerRef) -> bool {
    !player.is_creative(host).unwrap_or(false) && settings::server().consume_camo
}

/// Whether something is kept as a block for a frame; it may still be refused later.
pub fn makes_camo(host: &dyn Host, stack: &ItemStack) -> bool {
    maker(host, stack).is_some() || !is_ours(host, stack) && fluid::holds_fluids(host, stack)
}

/// The block that `stack` puts in a frame. `Some(None)`: it can't go in one; `None`: it isn't kept as a block.
pub fn camo_of(host: &dyn Host, stack: &ItemStack) -> Option<Option<BlockState>> {
    let maker = maker(host, stack)?;
    Some(fits(host, &maker).then_some(maker.state))
}

/// `FrameModifier.findMatching`: which of the four things for a frame it is.
pub fn modifier_of(host: &dyn Host, stack: &ItemStack) -> Option<usize> {
    MODIFIERS.iter().position(|modifier| modifier.is(host, stack))
}

fn is_ours(host: &dyn Host, stack: &ItemStack) -> bool {
    host.item_block(stack.item()).is_some_and(|block| states::number(block).is_some())
}

/// `CamoContainerFactories.findCamoFactory`.
fn maker(host: &dyn Host, stack: &ItemStack) -> Option<Maker> {
    if !is_ours(host, stack)
        && camo::kind_for(host, stack).is_none()
        && let Some(fluid) = fluid::in_bucket(host, stack)
    {
        return Some(Maker { state: fluid.state, kind: None, fluid: Some(fluid) });
    }
    let block = host.item_block(stack.item())?;
    if states::number(block).is_some() {
        return None;
    }
    Some(Maker { state: host.block_state_default(block)?, kind: camo::kind_for(host, stack), fluid: None })
}

/// Why a block can't go in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Blacklisted,
    KeepsThings,
    NotSolid,
}

/// `BlockCamoContainerFactory.isValidBlock`.
pub fn refused(host: &dyn Host, state: BlockState) -> Option<Refused> {
    let tagged = |tag: &str| block_in_tag(state.block(), tag).or_else(|| host.block_in_tag(state.block(), tag)) == Some(true);
    let blocks = host.block_states();
    if tagged("framedblocks:blacklisted") {
        Some(Refused::Blacklisted)
    } else if (blocks.has_block_entity(state) == Some(true) || blocks.block_entity_type(state).is_some())
        && !settings::server().block_entities
        && !tagged("framedblocks:blockentity_whitelisted")
    {
        Some(Refused::KeepsThings)
    } else if blocks.is_solid_render(state) != Some(true) && !tagged("framedblocks:frameable") {
        Some(Refused::NotSolid)
    } else {
        None
    }
}

fn gives_back(host: &dyn Host, player: PlayerRef) -> bool {
    player.is_creative(host).unwrap_or(false) || settings::server().consume_camo
}

fn give_back(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, camo: &Camo) {
    if let Some(item) = host.block_item(camo.state.block()).filter(|_| camo.fluid().is_none()) {
        giving::from_frame(host, player, hand, ItemStack::of(item));
    }
}

fn give(host: &mut dyn ServerHost, player: PlayerRef, item: &str) {
    if let Some(item) = Identifier::parse(item).ok().and_then(|id| host.item_key(&id)) {
        giving::item(host, player, item);
    }
}

pub fn take_one(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, stack: &ItemStack) {
    // The game gives back what a click took from a player in creative.
    if player.has_infinite_materials(host).unwrap_or(false) {
        return;
    }
    let Some(living) = host.living(player.entity()) else { return };
    if let Err(error) = living.set_hand_item(host, hand, stack.clone().shrink(1)) {
        say!("[{}] couldn't take an item: {error:?}", crate::ID);
    }
}

fn wear(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand) {
    if let Some(living) = host.living(player.entity()) {
        living.hurt_and_break(host, if hand == Hand::Off { EquipmentSlot::OffHand } else { EquipmentSlot::MainHand }, 1);
    }
}

pub struct Framed;

#[mod_api::horizon_part]
impl BlockPart for Framed {
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        place::put(level, event.state, event.context, &event.fluid)
    }

    fn update_shape(&self, level: &mut dyn LevelTicksHost, event: &mut UpdateShapeEvent) -> Option<BlockState> {
        place::update(level, event)
    }

    fn can_survive(&self, level: &dyn LevelHost, event: &mut CanSurviveEvent) -> Option<bool> {
        place::survives(level, event)
    }

    fn has_analog_output(&self, _: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        event.output |= crate::chest::holds(event.state) || tank::holds(event.state) || insides::of(event.state).is_some();
    }

    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        if tank::holds(event.state)
            && let Some(saved) = level.block_entity_data_at([event.pos.x, event.pos.y, event.pos.z])
        {
            event.output = tank::signal(&saved);
        }
        if insides::of(event.state).is_some_and(|(inside, _)| inside != Inside::Hopper) {
            let saved = level.block_entity_data_at([event.pos.x, event.pos.y, event.pos.z]);
            let blocks = level.block_states();
            let facing = event.state.property(&blocks, "facing").ok().flatten();
            let facing = facing.and_then(|name| Dir::ALL.into_iter().find(|dir| dir.name() == name));
            if let Some(signal) = insides::signal(event.state, saved.as_ref(), facing, Dir::ALL[event.face as usize]) {
                event.output = signal;
            }
        }
    }

    fn rotate(&self, context: &dyn WorldgenHost, event: &mut RotateEvent<'_>) {
        if event.rotation != StructureRotation::None
            && let Some(turned) = place::turned(context, event.state, event.rotation as usize - 1)
        {
            *event.rotated = turned;
        }
        structures::placing(context, *event.rotated);
    }

    fn mirror(&self, context: &dyn WorldgenHost, event: &mut MirrorEvent<'_>) {
        if event.mirror != StructureMirror::None
            && let Some(turned) = place::turned(context, event.state, event.mirror as usize + 2)
        {
            *event.mirrored = turned;
        }
        // `FramedCheckeredPanelSegmentBlock.mirror` also swaps its halves when nothing is mirrored, so in every structure. Ours doesn't (B97).
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let player = host.player(click.player)?;
        let level = player.entity().level(host)?;
        let mut placed = Placed::at(host, level, click.pos)?;
        let second = placed.second_hit(host, player, &click.hit);
        if held::is_item_frame(placed.block) {
            // A click that did nothing to the frame is for what hangs in it.
            let act = click.stack.and_then(|stack| Some((stack, placed.decide(host, player, click.hand, stack, second)?)));
            return Some(match act {
                Some((stack, act)) if !act.fails() => placed.act(host, player, click.hand, stack, second, act),
                _ => held::click(host, &mut placed, player, click.hand, click.stack),
            });
        }
        if potted::is_pot(placed.block) {
            let act = click.stack.and_then(|stack| Some((stack, placed.decide(host, player, click.hand, stack, second)?)));
            if let Some((stack, act)) = act.filter(|(_, act)| !act.fails()) {
                let result = placed.act(host, player, click.hand, stack, second, act);
                if result != InteractionResult::Consume {
                    return Some(result);
                }
            }
            return Some(potted::click(host, &mut placed, player, click.hand, click.stack));
        }
        let stack = click.stack?;
        if let Some(to) = rails::laid(placed.block, placed.own, click.hit.face, &stack.item().id(host)) {
            rails::lay(host, &mut placed, player, click.hand, stack, to);
            return Some(InteractionResult::Success);
        }
        let inside = insides::of(placed.state).map(|(inside, _)| inside);
        // The game's own block goes on with a click that did nothing to the frame.
        let act = placed.decide(host, player, click.hand, stack, second).filter(|act| inside.is_none_or(|inside| inside == Inside::Hopper || !act.fails()));
        Some(match act {
            Some(act) if tank::is_tank(placed.block) => {
                // `CONSUME_CAMO_FAILED` is for the tank too.
                let result = if act.fails() { InteractionResult::Consume } else { placed.act(host, player, click.hand, stack, second, act) };
                if result == InteractionResult::Consume { tank::click(host, &placed, player, click.hand) } else { result }
            }
            Some(act) => goes_on(placed.block, placed.act(host, player, click.hand, stack, second, act)),
            // The game's own sign goes on with it.
            None if sign::form(host, placed.state).is_some() => return None,
            None if tank::is_tank(placed.block) => tank::click(host, &placed, player, click.hand),
            None if inside == Some(Inside::Shelf) => return None,
            None if inside == Some(Inside::Books) => insides::click(host, &placed, player, click.hand, stack, &click.hit),
            None => potted::dye(host, &mut placed, player, stack).unwrap_or(InteractionResult::TryWithEmptyHand),
        })
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, event: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        if !insides::is_a(event.state, Inside::Books) {
            return None;
        }
        let player = host.player(event.click.player)?;
        let placed = Placed::at(host, player.entity().level(host)?, event.click.pos)?;
        Some(insides::click_empty(host, &placed, player, &event.click.hit))
    }

    /// `tryApplyCamoImmediately`: what the other hand holds goes in at once.
    fn set_placed_by(&self, host: &mut dyn ServerHost, event: &mut SetPlacedByEvent<'_>) {
        blueprint::placed(event.pos);
        // `FramedDoorBlock.setPlacedBy`: the upper half of a door is as the item says too.
        let door = Placed::at(host, event.level, event.pos).is_some_and(|placed| matches!(placed.block.kind, "framed_door" | "framed_iron_door"));
        let upper = door.then(|| [event.pos[0], event.pos[1] + 1, event.pos[2]]);
        for pos in std::iter::once(event.pos).chain(upper) {
            if let Some(stack) = event.stack.filter(|_| !blueprint::is_pasting())
                && let Some(mut placed) = Placed::at(host, event.level, pos)
            {
                carried::put(host, &mut placed, stack, Some(pos) == upper);
            }
        }
        let Some(id) = event.placer.and_then(|placer| placer.uuid(host)) else { return };
        let Some(player) = host.player(id) else { return };
        sign::placed(host, player, event.pos, event.stack);
        if let Some(mut placed) = Placed::at(host, event.level, event.pos).filter(|placed| matches!(placed.frame.special, Special::Owned(_))) {
            placed.change(host, |frame| frame.special = Special::Owned(Some(id)));
        }
        from_left_hand(host, event.level, player, event.pos);
        // `FramedDoorBlock.setPlacedBy`: the upper half takes one too.
        if let Some(upper) = upper {
            from_left_hand(host, event.level, player, upper);
        }
    }

    fn clone_item_stack(&self, host: &dyn Host, event: &mut CloneItemStackEvent<'_>) -> Option<ItemStack> {
        // `FramedDoubleSlabBlock`, `FramedDoublePanelBlock`: half of it, unless its camos are wanted too.
        let half = match event.block {
            _ if event.include_data => None,
            "framedblocks:framed_double_slab" => Some("framedblocks:framed_slab"),
            "framedblocks:framed_double_panel" => Some("framedblocks:framed_panel"),
            _ => None,
        };
        // `FramedWaterloggablePressurePlateBlock`: a plate that holds water has no item of its own.
        let dry = event.block.contains("waterloggable_").then(|| event.block.replace("waterloggable_", ""));
        if let Some(half) = dry.as_deref().or(half) {
            return ItemStack::new(host.item_key(&Identifier::parse(half).ok()?)?, 1);
        }
        if !event.block.ends_with("item_frame") {
            return None;
        }
        held::picked(host, host.level(event.dimension.key().id())?, [event.pos.x, event.pos.y, event.pos.z])
    }

    fn friction(&self, context: &dyn LoopContext, event: &mut FrictionEvent<'_>) {
        event.friction = like::friction(context.side() == LoopSide::Server, [event.pos.x, event.pos.y, event.pos.z], event.state, event.friction);
    }

    fn explosion_resistance(&self, level: &dyn LevelHost, event: &mut ExplosionResistanceEvent<'_>) -> Option<f32> {
        like::explosion(level, event)
    }

    fn map_color(&self, host: &dyn Host, event: &mut MapColorEvent) {
        like::on_map(host, event);
    }

    /// `shouldDisplayFluidOverlay`: water beside a frame that shows through looks as beside glass. Horizon asks once for every state, not
    /// for every place, and a state only says whether what is inside is solid.
    fn should_display_fluid_overlay(&self, _: &dyn ClientHost, event: &mut ShouldDisplayFluidOverlayEvent) {
        let clear = |(number, own): (u16, u16)| {
            let block = &tables().blocks[usize::from(number)];
            block.occludes() && !block.is(own, "solid")
        };
        event.overlay = states::known(event.state).is_some_and(clear);
    }

    fn can_entity_destroy(&self, host: &dyn Host, event: &mut CanEntityDestroyEvent) -> Option<bool> {
        like::destroy(host, event)
    }

    fn sound_type_v2(&self, level: LevelSide, event: &mut SoundTypeV2Event<'_>) {
        like::sound(&level, event);
    }

    fn play_break_sound(&self, host: &mut dyn ClientHost, event: &mut PlayBreakSoundEvent) -> Flow {
        ends(host, event.pos, event.state, BlockSoundCause::Break)
    }

    fn play_hit_sound(&self, host: &mut dyn ClientHost, event: &mut PlayHitSoundEvent) -> Flow {
        ends(host, event.pos, event.state, BlockSoundCause::Dig)
    }

    fn light_emission(&self, host: &dyn Host, event: &mut LightEmissionEvent) -> Option<u8> {
        let level = host.level(event.dimension.key().id())?;
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let entity = host.block_entity(level, pos)?;
        let own = host.block_states().light_emission(event.state).unwrap_or(0);
        let (block, _) = block_of(host, event.state)?;
        // `FramedTorchBlock.getLightEmission` and those like it ask the game's own torch or lantern, not the frame.
        if block.id.ends_with("torch") || block.id.ends_with("lantern") {
            return Some(own);
        }
        if let Some(frame) = like::known(level.dimension_id(), pos, entity) {
            return Some(own.max(light(host, &frame)));
        }
        let data = entity.data(host)?;
        // Most frames give no light: whether what is inside may be there only matters for those that do.
        let frame = Frame::of(host, Some(block.id), &data).halves(block.double());
        if light(host, &frame) <= own {
            return Some(own);
        }
        Some(own.max(light(host, &kept(host, (level, pos), frame))))
    }
}

/// Plays the sounds of a frame that is hit or breaks, instead of the one Horizon would play.
fn ends(host: &mut dyn ClientHost, pos: BlockPos, state: BlockState, cause: BlockSoundCause) -> Flow {
    let Some(sounds) = like::ends(&host.block_states(), [pos.x, pos.y, pos.z], state, cause) else { return Flow::Continue };
    for (sound, volume, pitch) in sounds {
        let position = [pos.x, pos.y, pos.z].map(|v| f64::from(v) + 0.5);
        let play = SoundPlay::at(&sound, SoundSource::Blocks, position).with_volume(volume).with_pitch(pitch);
        let _ = host.play_local_sound(&play, 0);
    }
    Flow::Cancel
}

/// `FramedFlowerPotBlock.getFlowerPotState`: the game's own pot with `plant` in it.
pub fn pot_of(host: &dyn Host, plant: BlockKey) -> Option<BlockKey> {
    let blocks = host.block_states();
    let id = blocks.name(plant).ok()?;
    host.block_key(&match id {
        "minecraft:azalea" => "minecraft:potted_azalea_bush".into(),
        "minecraft:flowering_azalea" => "minecraft:potted_flowering_azalea_bush".into(),
        _ => id.replacen(':', ":potted_", 1),
    })
}

/// A command wrote into the frame at `pos`: what it left out or can't be there is put right. As in the original, the block's state
/// follows only when the block is loaded again, or clicked.
pub fn told(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    if let Some(placed) = Placed::at(host, level, pos) {
        placed.save(host);
        placed.publish(host);
    }
}

/// A command is about to put `tag` into the frame at `pos`: what will really be in there is put into `tag` first, so that the game reads
/// it only once. Afterwards [`Placed::settle`] tells it to the rest.
pub fn telling(host: &dyn Host, level: LevelRef, pos: [i32; 3], tag: &mut mod_api::Tag) -> Option<Placed> {
    let mod_api::Tag::Compound(data) = tag else { return None };
    let placed = Placed::with(host, level, pos, |block| Some(kept(host, (level, pos), Frame::of(host, Some(block.id), data).halves(block.double()))))?;
    placed.complete(host, data);
    Some(placed)
}

/// What a command puts in the block entity `id`, as the original would have read it: every name gets the game's own in front when it says
/// none, a cover that isn't there is none, and only the hopper is a `BaseContainerBlockEntity`, which can be locked.
pub fn as_read(id: &str, tag: &mut mod_api::Tag) {
    let mod_api::Tag::Compound(data) = tag else { return };
    if id != "framedblocks:framed_hopper" {
        data.remove(&"lock".into());
    }
    for name in ["Items", "item", tank::FLUID] {
        if let Some(things) = data.get_mut(&name.into()) {
            whole_names(things);
        }
    }
    if let Some(mod_api::Tag::String(cover)) = data.get(&"overlay".into())
        && !cover.0.is_empty()
        && !crate::overlays::is_there(&cover.to_string_lossy())
    {
        data.remove(&"overlay".into());
    }
}

/// `Identifier.parse` for each `id` in there. What somebody writes on an item for himself stays as it is.
fn whole_names(tag: &mut mod_api::Tag) {
    match tag {
        mod_api::Tag::List(all) => all.iter_mut().for_each(whole_names),
        mod_api::Tag::Compound(parts) => {
            for (name, value) in parts.iter_mut() {
                match value {
                    mod_api::Tag::String(id) if is_one_of(&name.0, &["id"]) => {
                        let said = id.to_string_lossy();
                        if !said.contains(':') {
                            *id = format!("minecraft:{said}").as_str().into();
                        }
                    }
                    _ if is_one_of(&name.0, &["custom_data", "minecraft:custom_data"]) => {}
                    value => whole_names(value),
                }
            }
        }
        _ => {}
    }
}

/// Tells the drawing what the frame at `pos` looks like now.
fn show(host: &dyn Host, pos: [i32; 3], data: &Compound) {
    let frame = Frame::of(host, None, data);
    let slip = like::slip(&host.block_states(), &frame);
    let plant = plant_of(host, &frame);
    held::show(host, pos, &frame.special);
    store::put(pos, frame, slip, plant);
}

/// The pot of the plant in a flower pot: what is drawn is that one, without its pot.
pub fn plant_of(host: &dyn Host, frame: &Frame) -> Option<BlockState> {
    let Special::Plant(Some(plant)) = frame.special else { return None };
    BlockState::of(&host.block_states(), pot_of(host, plant)?, &[]).ok()
}

#[mod_api::horizon_part]
impl BlockEntityPart for Framed {
    fn block_entity(&self, _: LevelSide, event: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        let block = tables().block(event.block).filter(|block| !block.id.ends_with("framing_saw"))?;
        let mut data = Frame::fresh(block.id, block.double());
        if Form::of(block, block.default_state()).is_some() {
            sign::complete(&mut data);
        }
        if insides::keeps_last(block) {
            data.insert(insides::LAST.into(), Tag::Int(-1));
        }
        Some(data)
    }

    fn block_entity_collect_components(&self, event: &mut BlockEntityCollectComponentsEvent<'_>) -> Option<Compound> {
        let level = event.level.dimension_id();
        Some(carried::given(like::state_at(level, event.pos), Some((level, event.pos)), &event.entity.nbt))
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        Some(frame::sent(&event.entity.nbt))
    }

    fn block_entity_on_load(&self, host: HostSide, event: &mut BlockEntityOnLoadEvent) {
        match host {
            HostSide::Client(host) => {
                if let Some(data) = event.entity.data(host) {
                    show(host, event.pos, &data);
                }
            }
            HostSide::Server(host) => {
                let known = like::known(event.level.dimension_id(), event.pos, event.entity);
                let new = known.is_none();
                let placed = match known {
                    Some(frame) => Placed::with(host, event.level, event.pos, |_| Some(Frame::clone(&frame))),
                    None => Placed::at(host, event.level, event.pos),
                };
                if let Some(mut placed) = placed {
                    // An old world or a command may have left things out, or a block inside that can't be there.
                    if new {
                        placed.light_again(host);
                        placed.save(host);
                    }
                    placed.update_state(host);
                    chest::loaded(placed.level, placed.pos, placed.state);
                }
            }
        }
    }

    fn block_entity_data_received(&self, host: &dyn ClientHost, event: &mut BlockEntityDataReceivedEvent<'_>) {
        if let Some(pos) = event.entity.position(host) {
            show(host, pos, event.tag);
        }
    }

    fn on_chunk_unloaded(&self, host: HostSide, event: &mut OnChunkUnloadedEvent<'_>) {
        match host {
            HostSide::Client(_) => {
                store::remove(event.pos);
                held::hide(event.pos);
                chest::hide(event.pos);
                sign::hide(event.pos);
                exact::forget(event.pos[0] >> 4, event.pos[2] >> 4);
            }
            HostSide::Server(host) => {
                if let Some(level) = event.block_entity.level(host) {
                    like::forget(level.dimension_id(), event.pos);
                    chest::unloaded(level, event.pos);
                }
            }
        }
    }
}
