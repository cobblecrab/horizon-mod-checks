//! Choosing how a block will stand before it is put down: the original's `PlacementStateCycleStorage` and what belongs to it. Each player
//! has a choice for each item, which a key turns on and off, and holding another key while scrolling goes through what there is.
use crate::cut::Dir;
use crate::entity::block_of;
use crate::place::{At, by_yaw};
use crate::tables::{Block, Choice, State, tables};
use crate::tools::colored;
use crate::{ID, applicator, carried, draw, entity, joined, like, states};

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use mod_api::{
    AttachmentCodec, AttachmentError, BlockKey, BlockPos, BlockState, ClientHost, ClipBlock, ClipFluid, Compound, Direction, DrawContext, Flow, GuiDraw,
    GuiLayer, GuiLayerPlacement, Hand, Host, HostBlockStates, HostSide, InputKeyEvent, InteractionResult, ItemPart, ItemStack, KeyAction,
    KeyRegistration, LevelHost, LevelRef, MouseScrollingEvent, OwnerAttachmentType, PayloadCodec, PayloadId, PlacementContext, PlacementSource,
    PlayerRef, Registrar, ServerHost, Tag, Text, ToServer, TooltipEvent, UseOnEvent,
};

const TOGGLE: &str = "toggle_state_cycle";
const UNLOCK: &str = "unlock_state_cycle";
const CULLING: &str = "update_cull";
const WIPE: &str = "wipe_cache";
const LAYER: &str = "framedblocks:placement_state";

/// `CycleState`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Chosen {
    block: u16,
    state: State,
    active: bool,
}

/// A player's choices, by the number of the item's own block.
type Choices = Arc<BTreeMap<u16, Chosen>>;

/// Only the player themselves is told.
static CHOICES: OwnerAttachmentType<Choices> =
    OwnerAttachmentType::new(ID, "state_cycle_storage", Default::default, AttachmentCodec { encode, decode }).copy_on_death();

fn encode(choices: &Choices) -> Result<Compound, AttachmentError> {
    let string = |text: &str| Tag::String(text.into());
    let each = choices.iter().map(|(item, chosen)| {
        let block = &tables().blocks[usize::from(chosen.block)];
        let values = (0..block.properties.len()).map(|at| {
            let property = &block.properties[at];
            (property.name.into(), string(property.values[usize::from(block.value(chosen.state, at))]))
        });
        let state = [("id".into(), string(block.id)), ("properties".into(), Tag::Compound(values.collect()))];
        let chosen = [("state".into(), Tag::Compound(state.into())), ("active".into(), Tag::Byte(chosen.active.into()))];
        (tables().blocks[usize::from(*item)].id.into(), Tag::Compound(chosen.into()))
    });
    Ok([("states".into(), Tag::Compound(each.collect()))].into())
}

fn decode(saved: &Compound) -> Result<Choices, AttachmentError> {
    let text = |tag: Option<&Tag>| if let Some(Tag::String(text)) = tag { Some(text.to_string_lossy()) } else { None };
    let Some(Tag::Compound(all)) = saved.get(&"states".into()) else { return Err(AttachmentError::Decode) };
    let each = all.iter().filter_map(|(item, chosen)| {
        let item = tables().number(&item.to_string_lossy())?;
        let state = chosen.get("state")?;
        let number = tables().number(&text(state.get("id"))?)?;
        let block = &tables().blocks[usize::from(number)];
        block.choice.as_ref()?;
        let mut own = block.default_state();
        if let Some(Tag::Compound(values)) = state.get("properties") {
            for (name, value) in values {
                own = block.with(own, &name.to_string_lossy(), &text(Some(value))?);
            }
        }
        Some((item, Chosen { block: number, state: own, active: matches!(chosen.get("active"), Some(Tag::Byte(1))) }))
    });
    Ok(Arc::new(each.collect()))
}

/// The number of the block `stack` puts down, when there is something to choose about it.
fn item(host: &dyn Host, stack: &ItemStack) -> Option<u16> {
    let number = states::number(host.item_block(stack.item())?)?;
    tables().blocks[usize::from(number)].choice.is_some().then_some(number)
}

/// The other block of an item with two: the one for a wall, or for one of those its item's own.
fn partner(number: u16) -> Option<u16> {
    let blocks = &tables().blocks;
    let own = &blocks[usize::from(number)];
    (0..blocks.len() as u16).find(|&other| {
        let block = &blocks[usize::from(other)];
        other != number && block.item == own.item && block.choice.is_some()
    })
}

/// Which of the values that come by each property has now, the quickest first. `None`: that isn't one of what there is to choose.
fn turns(block: &Block, choice: &Choice, state: State) -> Option<Vec<(usize, usize)>> {
    let mut ways = choice.ways.clone();
    ways.sort_by_key(|(_, turn)| *turn);
    let at = |(way, _): &(u16, u16)| {
        let way = usize::from(*way);
        let value = block.get(state, tables().ways[way].property)?;
        Some((way, tables().ways[way].values.iter().position(|(name, _)| *name == value)?))
    };
    ways.iter().map(at).collect()
}

/// `SingleBlockStateCycleSpec.cycle`; the second says whether it went all the way round.
fn turned(block: &Block, choice: &Choice, mut state: State, forward: bool) -> Option<(State, bool)> {
    for (way, at) in turns(block, choice, state)? {
        let way = &tables().ways[way];
        let count = way.values.len();
        let to = if forward { (at + 1) % count } else { (at + count - 1) % count };
        state = block.with(state, way.property, way.values[to].0);
        if to != if forward { 0 } else { count - 1 } {
            return Some((state, false));
        }
    }
    Some((state, true))
}

/// `StateCycleSpec.cycle`: the next one, or the one before.
fn next(chosen: Chosen, forward: bool) -> Chosen {
    let blocks = &tables().blocks;
    let block = &blocks[usize::from(chosen.block)];
    let Some((state, round)) = block.choice.as_ref().and_then(|choice| turned(block, choice, chosen.state, forward)) else { return chosen };
    let other = partner(chosen.block).filter(|_| round).and_then(|other| {
        let block = &blocks[usize::from(other)];
        let choice = block.choice.as_ref()?;
        Some((other, if forward { choice.first } else { turned(block, choice, choice.first, false)?.0 }))
    });
    let (block, state) = other.unwrap_or((chosen.block, state));
    Chosen { block, state, ..chosen }
}

/// `getInitialState`: how the block would stand now is where choosing begins.
fn beginning(placed: (u16, State)) -> Option<(u16, State)> {
    let block = &tables().blocks[usize::from(placed.0)];
    let choice = block.choice.as_ref()?;
    let state = choice.ways.iter().fold(choice.first, |state, (way, _)| {
        let way = &tables().ways[usize::from(*way)];
        let value = block.get(placed.1, way.property).filter(|value| way.values.iter().any(|(name, _)| name == value));
        value.map_or(state, |value| block.with(state, way.property, value))
    });
    Some((placed.0, state))
}

/// How the block would stand if the player put it down where they look. `Err`: the original stumbles there, and nothing happens.
fn would_stand(host: &mut dyn ServerHost, player: PlayerRef, stack: &ItemStack, item: u16) -> Result<Option<(u16, State)>, ()> {
    let Some(aim) = aim(host, player, stack, item) else { return Ok(None) };
    let (level, context) = aim;
    let own = &tables().blocks[usize::from(item)];
    let pos = [context.pos.x, context.pos.y, context.pos.z];
    let of = |host: &mut dyn ServerHost, number: u16| {
        let key = states::key(number)?;
        level.state_for_placement(host, key, &context).ok().flatten()
    };
    let known = |state: Option<BlockState>| state.and_then(states::known);
    if own.id == "framedblocks:framed_banner" {
        // `StandingAndWallBlockItem`: the first side the player looks at that holds one.
        let wall = tables().number("framedblocks:framed_wall_banner").and_then(|wall| of(host, wall));
        let look = player.entity().view_vector(host).unwrap_or_default();
        for side in nearest(look, (!context.replace_clicked).then_some(context.face as usize)) {
            let state = match side {
                Dir::Up => continue,
                Dir::Down => of(host, item),
                _ => wall,
            };
            if let Some(state) = state.filter(|state| level.can_survive(host, pos, *state) == Ok(true)) {
                let free = level.is_unobstructed(host, pos, state) == Ok(true);
                return if !free {
                    Ok(None)
                } else if side == Dir::Down {
                    Ok(known(Some(state)))
                } else {
                    Err(())
                };
            }
        }
        return Ok(None);
    }
    if let Some(wall) = partner(item) {
        let flat = matches!(context.face, Direction::Up | Direction::Down);
        return Ok(known(of(host, if flat { item } else { wall })));
    }
    // A board and a layered cube look at the one that is there already.
    let there = level.block_state(host, pos).and_then(|there| block_of(host, there));
    let more = there.filter(|(block, _)| block.id == own.id && matches!(own.id, "framedblocks:framed_board" | "framedblocks:framed_layered_cube"));
    let state = match more {
        Some((block, now)) => {
            let side = Dir::ALL[context.face as usize];
            let at = At { around: None, pos, side, hit: context.hit, yaw: 0.0, looks: Dir::North, sneaks: false, water: false, replaces: false };
            joined::made(block, now, &at, context.replace_clicked).and_then(|(_, own, _)| states::made(&host.block_states(), item, own))
        }
        None => of(host, item),
    };
    let state = state.filter(|state| {
        level.can_survive(host, pos, *state) == Ok(true) && level.is_unobstructed(host, pos, *state) == Ok(true)
    });
    Ok(known(state))
}

/// `Direction.orderedByNearest` and, for a block beside the clicked one, `BlockPlaceContext.getNearestLookingDirections`.
fn nearest(look: [f64; 3], beside: Option<usize>) -> Vec<Dir> {
    let mut sides = Dir::ALL.to_vec();
    let along = |side: &Dir| (0..3).map(|i| look[i] * f64::from(side.normal()[i])).sum::<f64>();
    sides.sort_by(|a, b| along(b).total_cmp(&along(a)));
    if let Some(face) = beside {
        let back = Dir::ALL[face].opposite();
        sides.retain(|side| *side != back);
        sides.insert(0, back);
    }
    sides
}

/// `Item.getPlayerPOVHitResult` and the `BlockPlaceContext` of a click there.
fn aim(host: &dyn Host, player: PlayerRef, stack: &ItemStack, item: u16) -> Option<(LevelRef, PlacementContext)> {
    let entity = player.entity();
    let level = entity.level(host)?;
    let (eye, look, [yaw, pitch]) = (entity.eye_position(host)?, entity.view_vector(host)?, entity.rotation(host)?);
    let reach = host.living(entity)?.attribute_value(host, "minecraft:block_interaction_range")?;
    let to: [f64; 3] = std::array::from_fn(|i| eye[i] + look[i] * reach);
    let hit = level.clip(host, eye, to, ClipBlock::Outline, ClipFluid::None)?;
    let there = level.block_state(host, hit.block)?;
    let sneaking = entity.is_shift_key_down(host).unwrap_or(false);
    let side = Dir::ALL[hit.face as usize];
    // Going into a slab, a panel, a layered cube or a board that is there counts as taking its place.
    let joins = block_of(host, there).is_some_and(|(block, own)| {
        let at = At { around: None, pos: hit.block, side, hit: hit.location, yaw, looks: by_yaw(yaw), sneaks: sneaking, water: false, replaces: false };
        states::known(there).is_some_and(|(number, _)| number == item)
            && joined::fits(block, own, &at, true, !carried::camos(host, stack).is_empty(), false)
    });
    let replaces = joins || host.block_states().replaceable(there) == Some(true);
    let pos = if replaces { hit.block } else { std::array::from_fn(|i| hit.block[i] + side.normal()[i]) };
    let block = |[x, y, z]: [i32; 3]| BlockPos { x, y, z };
    let mut context = PlacementContext::new(block(pos), Direction::ALL[side as usize], Some(stack.item()));
    context.hit_pos = block(hit.block);
    context.hit = hit.location;
    context.inside = hit.inside;
    context.replace_clicked = replaces;
    context.set_source(PlacementSource::Player { yaw, pitch, sneaking });
    Some((level, context))
}

fn save(host: &mut dyn ServerHost, player: PlayerRef, choices: Choices) {
    if let Err(error) = CHOICES.set(host.attachments(), player.uuid(), choices) {
        say!("[{ID}] couldn't keep how a block will stand: {error:?}");
    }
}

/// `ServerboundStateCycleActionPayload.handle`.
fn asked(host: &mut dyn ServerHost, player: PlayerRef, action: i32) {
    let Some(stack) = host.living(player.entity()).and_then(|living| living.hand_item(host, Hand::Main)) else { return };
    let Some(item) = item(host, &stack) else { return };
    let Ok(mut choices) = CHOICES.get(host.attachments(), player.uuid()) else { return };
    let had = choices.get(&item).copied();
    let to = match (action.rem_euclid(3), had) {
        (0, had) => {
            let first = || tables().blocks[usize::from(item)].choice.as_ref().map(|choice| Chosen { block: item, state: choice.first, active: false });
            let Some(mut chosen) = had.or_else(first) else { return };
            if !chosen.active {
                MANUAL.set(None);
                match would_stand(host, player, &stack, item) {
                    Ok(Some(placed)) => {
                        if let Some((block, state)) = beginning(placed) {
                            (chosen.block, chosen.state) = (block, state);
                        }
                    }
                    Ok(None) => {}
                    Err(()) => {
                        Arc::make_mut(&mut choices).insert(item, chosen);
                        return save(host, player, choices);
                    }
                }
            }
            chosen.active = !chosen.active;
            let word = if chosen.active { "enabled" } else { "disabled" };
            let _ = player.action_bar(host, Text::translate(format!("msg.framedblocks.state_cycling.{word}"), vec![]));
            chosen
        }
        (action, Some(chosen)) if chosen.active => next(chosen, action == 1),
        _ => return,
    };
    if had != Some(to) {
        Arc::make_mut(&mut choices).insert(item, to);
        save(host, player, choices);
    }
}

/// `framedblocks:toggle_state_cycle`: 0 turns choosing on or off, 1 goes forward and 2 back.
#[derive(PayloadCodec)]
struct Asks {
    action: i32,
}

static ASKS: OnceLock<ToServer<Asks>> = OnceLock::new();

pub fn register(registrar: &mut dyn Registrar) {
    for (id, key) in [(CULLING, ""), (WIPE, ""), (TOGGLE, "key.keyboard.y"), (UNLOCK, "key.keyboard.left.control")] {
        let key = KeyRegistration::new(id, if key.is_empty() { "key.keyboard.unknown" } else { key });
        registrar.register_key_mapping(key.label(&format!("framedblocks.key.{id}")).category("key.category.framedblocks.main"));
    }
    let mut payloads = registrar.payload_handlers();
    let mut view = payloads.registrar("1");
    let _ = ASKS.set(view.play_to_server_typed::<Asks>(PayloadId(format!("{ID}:{TOGGLE}")), |asks, cx| {
        let id = cx.player().map_err(|e| format!("{e:?}"))?.uuid();
        let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
        if let Some(player) = host.player(id) {
            asked(host, player, asks.action);
        }
        Ok(())
    }));
    for block in tables().blocks.iter().filter(|block| block.own_item()) {
        let key = registrar.item_key(block.id);
        registrar.item_part(key, Puts);
    }
}

/// The local player's own choices, as the server last said.
static MINE: Mutex<Option<Choices>> = Mutex::new(None);

fn mine() -> Choices {
    MINE.lock().unwrap_or_else(PoisonError::into_inner).clone().unwrap_or_default()
}

pub fn on_client(host: &mut dyn ClientHost) {
    MANUAL.set(None);
    let id = host.local_player().map(|player| player.uuid());
    let now = id.and_then(|id| CHOICES.get_existing(host.attachments(), id).ok().flatten());
    let mut mine = MINE.lock().unwrap_or_else(PoisonError::into_inner);
    if *mine != now {
        *mine = now;
    }
}

pub fn on_server() {
    MANUAL.set(None);
}

/// What the local player chose for `stack`, while choosing is on.
fn choice_of(host: &dyn Host, stack: &ItemStack) -> Option<Chosen> {
    mine().get(&item(host, stack)?).copied().filter(|chosen| chosen.active)
}

fn send(host: &mut dyn ClientHost, action: i32) {
    if let Some(asks) = ASKS.get() {
        let _ = asks.send(host, &Asks { action });
    }
}

/// `KeyMappings.onClientTick`.
pub fn key(host: &mut dyn ClientHost, event: &InputKeyEvent<'_>) {
    if event.action == KeyAction::Release || !host.playing() || host.current_screen().is_some() {
        return;
    }
    let is_on = |id: &str| host.mod_key(ID, id).is_some_and(|(on, _)| on == event.key);
    let pressed = [CULLING, WIPE, TOGGLE].map(is_on);
    if pressed[0]
        && let Some(message) = culled(host)
    {
        let _ = host.show_action_bar(message);
    }
    if pressed[1] {
        draw::exact::clear();
        let _ = host.show_action_bar(Text::literal("Model cache cleared"));
    }
    if pressed[2] && host.local_held_stack(Hand::Main).is_some_and(|stack| item(&*host, &stack).is_some()) {
        send(host, 0);
    }
}

/// What a frame hides is always up to date here, so there is only something to say.
fn culled(host: &dyn ClientHost) -> Option<Text> {
    let player = host.local_player()?;
    let entity = player.entity();
    let (eye, look) = (entity.eye_position(host)?, entity.view_vector(host)?);
    let reach = host.living(entity)?.attribute_value(host, "minecraft:block_interaction_range")?;
    let level = entity.level(host)?;
    let hit = level.clip(host, eye, std::array::from_fn(|i| eye[i] + look[i] * reach), ClipBlock::Outline, ClipFluid::None)?;
    let (block, _) = block_of(host, level.block_state(host, hit.block)?).filter(|_| !hit.miss)?;
    let [x, y, z] = hit.block;
    let name = Text::translate(format!("block.{}", block.id.replace(':', ".")), vec![]);
    Some(Text::literal("Culling updated for '").append(name).append(Text::literal("' at ")).append(Text::literal(format!("{{x={x}, y={y}, z={z}}}"))))
}

/// `ClientEventHandler.onScrollInput`.
pub fn scroll(host: &mut dyn ClientHost, event: &MouseScrollingEvent) -> Flow {
    let chooses = event.scroll[1].abs() >= 1.0e-5
        && host.local_held_stack(Hand::Main).is_some_and(|stack| choice_of(&*host, &stack).is_some())
        && host.is_down(ID, UNLOCK);
    if !chooses {
        return Flow::Continue;
    }
    send(host, if event.scroll[1] < 0.0 { 1 } else { 2 });
    Flow::Cancel
}

/// The title, and a line for each property.
fn lines(chosen: Chosen) -> Vec<Text> {
    let block = &tables().blocks[usize::from(chosen.block)];
    let mut lines = vec![colored(Text::translate("label.framedblocks.state_cycling.selected_state", vec![]), "#E0E0E0")];
    for (way, _) in block.choice.iter().flat_map(|choice| &choice.ways) {
        let way = &tables().ways[usize::from(*way)];
        let value = block.get(chosen.state, way.property);
        for said in way.values.iter().filter(|(name, _)| Some(*name) == value).flat_map(|(_, said)| said) {
            let value = if said.value.contains('.') { Text::translate(said.value, vec![]) } else { Text::literal(said.value) };
            let line = colored(Text::translate(said.label, vec![colored(value, said.color)]), "gold");
            lines.push(Text::translate("desc.framedblocks.generic.indent", vec![line]));
        }
    }
    lines
}

pub fn layer() -> GuiLayer {
    GuiLayer { id: LAYER.into(), placement: GuiLayerPlacement::AboveAll }
}

/// `PlacementStateCycleOverlay.render`.
pub fn draw(host: &dyn ClientHost, layer: &str, draw: &mut dyn DrawContext, height: i32) {
    if layer != LAYER {
        return;
    }
    let Some(chosen) = host.local_held_stack(Hand::Main).and_then(|stack| choice_of(host, &stack)) else { return };
    let lines = lines(chosen);
    if lines.len() < 2 {
        return;
    }
    let wide = lines.iter().map(|line| host.text_width(line).unwrap_or(0)).max().unwrap_or(0);
    let high = 10 * lines.len() as i32 - 1;
    let (x, y) = (9, height - 9 - 1 - high);
    crate::saw_screen::tooltip_box(draw, [x, y, wide, high]);
    let mut all = Vec::new();
    all.extend(lines.into_iter().enumerate().map(|(at, text)| GuiDraw::Text {
        text,
        x,
        y: y + 1 + 10 * at as i32,
        color: 0xFF40_4040,
        shadow: true,
    }));
    let _ = draw.gui_paint(&all);
}

/// A chosen block that is about to be put down by a click.
#[derive(Clone, Copy)]
struct Manual {
    clicked: ([i32; 3], [i32; 3], [f64; 3]),
    chosen: Chosen,
    /// Where it goes, once the game said so.
    at: Option<[i32; 3]>,
}

thread_local! {
    static MANUAL: Cell<Option<Manual>> = const { Cell::new(None) };
}

/// Every framed block's item.
struct Puts;

#[mod_api::horizon_part]
impl ItemPart for Puts {
    /// Remembers what the player chose for the block the game puts down next.
    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        MANUAL.set(None);
        let mut host = host;
        like::puts(Some(match &host {
            HostSide::Client(host) => sounds_like(&**host, event, None),
            HostSide::Server(host) => sounds_like(&**host, event, host.player(event.player)),
        }));
        let chosen = match &mut host {
            HostSide::Client(host) => choice_of(&**host, event.stack),
            HostSide::Server(host) => {
                let item = item(&**host, event.stack);
                let choices = item.and_then(|_| CHOICES.get_existing(host.attachments(), event.player).ok().flatten());
                choices.zip(item).and_then(|(choices, item)| choices.get(&item).copied()).filter(|chosen| chosen.active)
            }
        };
        if let Some(chosen) = chosen {
            MANUAL.set(Some(Manual { clicked: (event.pos, event.face, event.hit.point), chosen, at: None }));
        }
        joined::click(host, event, chosen.map(|chosen| chosen.state))
    }

    /// `appendDefaultHoverText`.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let Some(number) = host.item_block(event.stack.item()).and_then(states::number) else { return };
        let id = tables().blocks[usize::from(number)].id;
        let turns_over = ["slope_edge_slab", "slope_slab", "flat_slope_slab_corner", "flat_inner_slope_slab_corner"];
        let mut said = Vec::new();
        if id.strip_prefix("framedblocks:framed_").is_some_and(|name| turns_over.contains(&name)) {
            said.push(crate::tools::italic(Text::translate("desc.framedblocks.slope_slab.place_upside_down", vec![])));
        }
        said.extend(carried::told(host, &carried::camos(host, event.stack)));
        said.extend(choice_of(host, event.stack).map(lines).unwrap_or_default());
        if id == crate::tank::TANK {
            said.push(crate::tank::told(host, event.stack));
        }
        event.lines.extend(said.into_iter().map(|text| (text, 0xFFFF_FFFF)));
    }
}

/// What will be in the block that `event` puts down when it is heard. The player who does it hears it before what their other hand
/// holds goes in; `player` is given for the others.
fn sounds_like(host: &dyn Host, event: &UseOnEvent<'_>, player: Option<PlayerRef>) -> [Option<BlockKey>; 2] {
    let mut camos = carried::camos(host, event.stack).into_iter().map(|camo| Some(camo?.state.block()));
    let mut camos = [0, 1].map(|_| camos.next().flatten());
    let block = host.item_block(event.stack.item()).and_then(states::number).map(|number| &tables().blocks[usize::from(number)]);
    if camos[0].is_none()
        && event.hand == Hand::Main
        && block.is_some_and(|block| !block.double())
        && let Some(player) = player.filter(|player| !player.is_singleplayer_owner(host))
        && let Some(other) = host.living(player.entity()).and_then(|living| living.hand_item(host, Hand::Off))
    {
        let other = if entity::is(host, &other, applicator::APPLICATOR) { applicator::ready(host, &other) } else { Some(other) };
        camos[0] = other.and_then(|other| entity::camo_of(host, &other)).flatten().map(|state| state.block());
    }
    camos
}

/// `IFramedBlockItem.getPlacementState`: what the player chose, for the block the game puts down now. `None`: they chose nothing.
pub fn chosen(around: &dyn LevelHost, context: &PlacementContext, water: bool) -> Option<(u16, State)> {
    let mut manual = MANUAL.get()?;
    let pos = |pos: BlockPos| [pos.x, pos.y, pos.z];
    let face = Dir::ALL[context.face as usize].normal();
    if (pos(context.hit_pos), face, context.hit) != manual.clicked || matches!(context.placer(), PlacementSource::Directional { .. }) {
        return None;
    }
    let at = pos(context.pos);
    manual.at = Some(at);
    MANUAL.set(Some(manual));
    let Chosen { block: number, state, .. } = manual.chosen;
    let block = &tables().blocks[usize::from(number)];
    let state = finished(around, block, state, at);
    Some((number, block.with(state, "waterlogged", if water { "true" } else { "false" })))
}

/// As a click with the block's item begins, for the picture of what it would put down. [`previewed`] has to follow.
pub fn preview(item: u16, pos: [i32; 3], face: [i32; 3], point: [f64; 3]) {
    let chosen = mine().get(&item).copied().filter(|chosen| chosen.active);
    MANUAL.set(chosen.map(|chosen| Manual { clicked: (pos, face, point), chosen, at: None }));
}

pub fn previewed() {
    MANUAL.set(None);
}

/// How the player chose that the block of `item` will stand.
pub fn picked(item: u16) -> Option<State> {
    mine().get(&item).filter(|chosen| chosen.active).map(|chosen| chosen.state)
}

/// `PlacementStatePostProcessor`: what isn't the player's to choose.
fn finished(around: &dyn LevelHost, block: &Block, state: State, at: [i32; 3]) -> State {
    let powered = |high: i32| around.try_has_neighbor_signal([at[0], at[1] + high, at[2]]).unwrap_or(false);
    let flag = |state, name, on: bool| block.with(state, name, if on { "true" } else { "false" });
    let open = |on: bool| flag(flag(state, "powered", on), "open", on);
    match block.id.strip_prefix("framedblocks:framed_").unwrap_or_default() {
        name @ ("prism_corner" | "inner_prism_corner" | "double_prism_corner") => flag(state, "offset", (at[1] % 2 != 0) == (name == "prism_corner")),
        "door" | "iron_door" => open(powered(0) || powered(1)),
        "gate" | "iron_gate" | "trapdoor" | "iron_trapdoor" => open(powered(0)),
        "fence_gate" => {
            let facing = block.get(state, "facing").map_or(Dir::North, crate::place::dir);
            let wall = |to: Dir| {
                let by = to.normal();
                let beside = around.block_state(std::array::from_fn(|i| at[i] + by[i]));
                beside.is_some_and(|beside| crate::place::tagged(around, beside, "minecraft:walls"))
            };
            flag(open(powered(0)), "in_wall", wall(facing.clockwise()) || wall(facing.counterclockwise()))
        }
        "prism" | "elevated_inner_prism" | "elevated_inner_double_prism" | "sloped_prism" | "elevated_inner_sloped_prism"
        | "elevated_inner_double_sloped_prism" => {
            let way = block.get(state, "facing_axis").or_else(|| block.get(state, "facing_dir")).unwrap_or_default();
            flag(state, "alt_slope", way.starts_with("up_") || way.starts_with("down_"))
        }
        _ => state,
    }
}

/// Whether `state` goes at `pos` whoever stands there. The original forgets to look for a block with a floor and a wall version, and for
/// every block the player chose.
pub fn goes_anywhere(pos: [i32; 3], state: BlockState) -> bool {
    let Some((number, _)) = states::known(state).filter(|_| !crate::ghost::is_strict()) else { return false };
    let block = &tables().blocks[usize::from(number)];
    block.choice.is_some() && partner(number).is_some()
        || MANUAL.get().is_some_and(|manual| manual.at == Some(pos) && manual.chosen.block == number)
}

#[cfg(test)]
#[path = "choose_tests.rs"]
mod tests;
