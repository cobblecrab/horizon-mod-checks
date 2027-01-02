//! The original's `FramedBlueprintItem`: copies a framed block and puts it down again.
use crate::bent;
use crate::camo::{self, Camo};
use crate::entity::{Placed, is};
use crate::frame::{Frame, Special};
use crate::overlays;
use crate::settings;
use crate::tables::{Block, State, tables};
use crate::tools::{BLUEPRINT, colored, line};

use std::cell::RefCell;

use mod_api::{
    BlockMetadata, Component, Compound, Hand, Host, HostBlockStates, HostSide, Identifier, InteractionResult, ItemPart, ItemStack, PlayerRef,
    Registrar, ServerHost, Tag, Text, TooltipEvent, UseItemEvent, UseOnEvent, ClientHost,
};

/// `framedblocks:blueprint_data`, as it is saved.
pub struct Copied;

impl Component for Copied {
    type Value = Compound;
    fn id(&self) -> &str {
        "framedblocks:blueprint_data"
    }
    fn decode(&self, value: &Tag) -> Option<Compound> {
        if let Tag::Compound(value) = value { Some(value.clone()) } else { None }
    }
    fn encode(&self, value: Compound) -> Tag {
        Tag::Compound(value)
    }
}

/// `minecraft:block_state`: the state an item puts its block down in.
struct Properties;

impl Component for Properties {
    type Value = Compound;
    fn id(&self) -> &str {
        "minecraft:block_state"
    }
    fn decode(&self, value: &Tag) -> Option<Compound> {
        Copied.decode(value)
    }
    fn encode(&self, value: Compound) -> Tag {
        Tag::Compound(value)
    }
}

const FLAGS: [&str; 4] = ["glowing", "intangible", "reinforced", "emissive"];
const DOORS: [&str; 2] = ["framedblocks:framed_door", "framedblocks:framed_iron_door"];
/// `DyeColor.getName`, by number.
const DYES: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black",
];

/// The number of a colour.
pub fn dye(name: &str) -> Option<u8> {
    DYES.iter().position(|dye| *dye == name).map(|at| at as u8)
}

pub fn dye_name(id: u8) -> &'static str {
    DYES[usize::from(id) % 16]
}

fn text(tag: &Compound, name: &str) -> Option<String> {
    if let Some(Tag::String(text)) = tag.get(&name.into()) { Some(text.to_string_lossy()) } else { None }
}

fn string(text: &str) -> Tag {
    Tag::String(text.into())
}

fn compound<'a>(tag: &'a Compound, name: &str) -> Option<&'a Compound> {
    if let Some(Tag::Compound(inner)) = tag.get(&name.into()) { Some(inner) } else { None }
}

fn on(tag: &Compound, name: &str) -> bool {
    matches!(tag.get(&name.into()), Some(Tag::Byte(value)) if *value != 0)
}

/// The block that was copied. `None`: the blueprint is empty.
fn block(data: &Compound) -> Option<&'static Block> {
    tables().block(&text(data, "block")?)
}

/// The kind of the extra thing a block keeps, and the thing.
fn extra(host: &dyn Host, special: &Special) -> Option<(&'static str, Tag)> {
    Some(match special {
        Special::None | Special::Owned(_) | Special::Held { .. } => return None,
        Special::Rings(color) => ("framedblocks:target_color", string(DYES[usize::from(*color) % 16])),
        Special::Plant(plant) => {
            let id = plant.and_then(|plant| host.block_states().name(plant).ok().map(str::to_owned));
            ("framedblocks:potted_flower", string(id.as_deref().unwrap_or("minecraft:air")))
        }
        Special::Halved(height) => ("framedblocks:adjustable_double_block", Tag::Int(*height)),
        Special::Pushed(offsets) => ("framedblocks:collapsible_copycat_block", Tag::Int(*offsets)),
    })
}

/// `FramedBlockEntity.writeToBlueprint`.
fn written(host: &dyn Host, placed: &Placed) -> Compound {
    let blocks = host.block_states();
    let mut data = Compound::new();
    data.insert("block".into(), string(placed.block.id));
    let (frame, double) = (&placed.frame, placed.block.double());
    if double || frame.camos[0].is_some() {
        let camos = frame.camos.iter().take(if double { 2 } else { 1 });
        let camos = camos.map(|camo| {
            Tag::Compound(match camo {
                Some(camo) => camo.write(&blocks),
                None => [("type".into(), string(camo::EMPTY))].into(),
            })
        });
        data.insert("camos".into(), Tag::List(camos.collect()));
    }
    if let Some(overlay) = &frame.overlay {
        data.insert("overlay".into(), string(overlay));
    }
    for (name, on) in FLAGS.into_iter().zip([frame.glowing, frame.intangible, frame.reinforced, frame.emissive]) {
        if on {
            data.insert(name.into(), Tag::Byte(1));
        }
    }
    if let Some((mut kind, mut value)) = extra(host, &frame.special) {
        if placed.block.id == "framedblocks:framed_collapsible_block" {
            kind = "framedblocks:collapsible_block";
            value = Tag::Compound([("offsets".into(), value)].into());
        }
        data.insert("custom_data".into(), custom(kind, value));
    }
    data
}

fn custom(kind: &str, value: Tag) -> Tag {
    Tag::Compound([("type".into(), string(kind)), ("value".into(), value)].into())
}

/// `BlueprintCopyBehaviour.getPropertiesToCopy`.
fn properties(block: &Block, own: State) -> Vec<&'static str> {
    let has = |name: &&str| block.property(name).is_some();
    let faces = |state: State| block.get(state, "faces").and_then(|faces| faces.parse::<u8>().ok()).unwrap_or(0).count_ones();
    match block.id {
        "framedblocks:framed_board" => return if faces(own) > 1 { vec!["faces"] } else { vec![] },
        "framedblocks:framed_chest" => return vec!["latch"],
        "framedblocks:framed_collapsible_block" => return vec!["face", "rot_split_line"],
        "framedblocks:framed_tube" => return vec!["thick"],
        _ => {}
    }
    let mut copied: Vec<&str> = ["alt_slope", "copycat_style"].into_iter().filter(|name| block.is(own, name)).collect();
    if block.is(own, "locked") {
        copied.extend(["shape", "type", "north", "east", "south", "west", "up", "x_axis", "y_asix", "z_axis", "locked"].iter().filter(|name| has(name)));
    }
    if block.id.ends_with("lantern") {
        copied.push("chain");
    }
    copied
}

/// `writeBlueprint`.
fn copy(host: &dyn Host, placed: &Placed) -> Compound {
    let mut data = written(host, placed);
    if DOORS.contains(&placed.block.id) {
        let top = placed.block.get(placed.own, "half") == Some("upper");
        let [x, y, z] = placed.pos;
        let other = Placed::at(host, placed.level, [x, if top { y - 1 } else { y + 1 }, z]).filter(|other| DOORS.contains(&other.block.id));
        let other = other.map_or_else(|| [("block".into(), string("minecraft:air"))].into(), |other| written(host, &other));
        let (mut lower, upper) = if top { (other, data) } else { (data, other) };
        lower.insert("custom_data".into(), custom(Copied.id(), Tag::Compound(upper)));
        data = lower;
    }
    let copied = properties(placed.block, placed.own);
    if !copied.is_empty() {
        let state = copied.into_iter().map(|name| (name.into(), string(placed.block.get(placed.own, name).unwrap_or_default())));
        data.insert("blockstate".into(), Tag::Compound(state.collect()));
    }
    data
}

fn camos(host: &dyn Host, data: &Compound) -> Vec<Option<Camo>> {
    let Some(Tag::List(camos)) = data.get(&"camos".into()) else { return Vec::new() };
    camos.iter().map(|camo| Camo::of(host, camo)).collect()
}

/// What is kept for the upper half of a door.
fn second(data: &Compound) -> Option<&Compound> {
    let custom = compound(data, "custom_data")?;
    (text(custom, "type")? == Copied.id()).then(|| compound(custom, "value")).flatten()
}

/// `collectMaterials`: what it costs to put it down.
fn materials(host: &dyn Host, data: &Compound) -> Vec<ItemStack> {
    let item = |id: &str| Identifier::parse(id).ok().and_then(|id| host.item_key(&id));
    let Some(block) = block(data) else { return Vec::new() };
    let of_block = || host.block_key(block.id).and_then(|key| host.block_item(key));
    let (own, count) = match block.id {
        "framedblocks:framed_double_slab" => (item("framedblocks:framed_slab"), 2),
        "framedblocks:framed_double_panel" => (item("framedblocks:framed_panel"), 2),
        "framedblocks:framed_board" => {
            let faces = compound(data, "blockstate").and_then(|state| text(state, "faces")).and_then(|faces| faces.parse::<u8>().ok());
            (of_block(), faces.map_or(1, |faces| faces.count_ones()))
        }
        _ => (of_block(), 1),
    };
    let mut all: Vec<ItemStack> = own.and_then(|item| ItemStack::new(item, count)).into_iter().collect();
    let halves: Vec<&Compound> = [Some(data), second(data).filter(|_| DOORS.contains(&block.id))].into_iter().flatten().collect();
    if settings::server().consume_camo {
        let mut merged: Vec<ItemStack> = Vec::new();
        for camo in halves.iter().flat_map(|half| camos(host, half)).flatten() {
            let Some(item) = host.block_item(camo.state.block()) else { continue };
            match merged.iter_mut().find(|stack| stack.item() == item) {
                Some(stack) => {
                    let _ = stack.grow(1);
                }
                None => merged.push(ItemStack::of(item)),
            }
        }
        all.extend(merged);
    }
    let items = ["minecraft:glowstone_dust", "framedblocks:phantom_paste", "framedblocks:framed_reinforcement", "framedblocks:glow_paste"];
    for (name, id) in FLAGS.into_iter().zip(items) {
        // A door can't be made intangible.
        let halves = if name == "intangible" && DOORS.contains(&block.id) { &[][..] } else { &halves[..] };
        let count = halves.iter().filter(|half| on(half, name)).count() as u32;
        all.extend(item(id).and_then(|item| ItemStack::new(item, count)).filter(|_| count > 0));
    }
    if block.id == "framedblocks:framed_flower_pot"
        && let Some(plant) = compound(data, "custom_data").and_then(|custom| text(custom, "value")).filter(|id| id != "minecraft:air")
    {
        all.extend(host.block_key(&plant).and_then(|key| host.block_item(key)).map(ItemStack::of));
    }
    all
}

/// `canCopyAllCamos`: a fluid can't be paid for.
fn has_fluid(host: &dyn Host, player: PlayerRef, data: &Compound) -> bool {
    let halves = [Some(data), second(data)].into_iter().flatten();
    !player.has_infinite_materials(host).unwrap_or(false)
        && settings::server().consume_camo
        && halves.flat_map(|half| camos(host, half)).flatten().any(|camo| camo.fluid().is_some())
}

/// The materials a player doesn't have enough of.
fn missing(host: &dyn Host, player: PlayerRef, data: &Compound) -> Vec<ItemStack> {
    if player.has_infinite_materials(host).unwrap_or(false) {
        return Vec::new();
    }
    let there = player.inventory(host).unwrap_or_default();
    let mut needed = materials(host, data);
    needed.retain(|stack| there.iter().filter(|own| own.item() == stack.item()).map(ItemStack::count).sum::<u32>() < stack.count());
    needed
}

/// `consumeItems`.
fn consume(host: &mut dyn ServerHost, player: PlayerRef, data: &Compound) {
    let mut needed: Vec<(ItemStack, u32)> = materials(host, data).into_iter().map(|stack| (stack.clone(), stack.count())).collect();
    for (slot, stack) in player.inventory_slots(host).unwrap_or_default() {
        let mut left = stack.count();
        for (material, count) in needed.iter_mut().filter(|(material, _)| material.item() == stack.item()) {
            let _ = material;
            let taken = left.min(*count);
            left -= taken;
            *count -= taken;
        }
        if left < stack.count()
            && let Err(error) = player.set_inventory_slot(host, slot, stack.shrink_to(left))
        {
            say!("[{}] couldn't take a material: {error:?}", crate::ID);
        }
    }
}

trait ShrinkTo {
    fn shrink_to(self, left: u32) -> Option<ItemStack>;
}

impl ShrinkTo for ItemStack {
    fn shrink_to(self, left: u32) -> Option<ItemStack> {
        let by = self.count() - left;
        self.shrink(by)
    }
}

/// A block being put down by a blueprint.
struct Pasting {
    player: u128,
    hand: Hand,
    blueprint: ItemStack,
    data: Compound,
    /// Whether the world does it, and not a player's own game that guesses.
    real: bool,
    /// Where it came to be.
    at: Option<[i32; 3]>,
}

thread_local! {
    static PASTING: RefCell<Option<Pasting>> = const { RefCell::new(None) };
}

/// Whether the game is now putting down a blueprint's block. What is in the hand then isn't what the player holds.
pub fn is_pasting() -> bool {
    PASTING.with_borrow(Option::is_some)
}

/// The same, in the world: the block that was clicked had its turn already.
pub fn is_really_pasting() -> bool {
    PASTING.with_borrow(|pasting| pasting.as_ref().is_some_and(|pasting| pasting.real))
}

/// The block was put down.
pub fn placed(pos: [i32; 3]) {
    PASTING.with_borrow_mut(|pasting| {
        if let Some(pasting) = pasting {
            pasting.at.get_or_insert(pos);
        }
    });
}

/// What a click with a blueprint does.
pub enum Paste {
    /// It isn't one with something on it.
    No,
    Fails,
    /// It puts this down; the game does that as for any block, with this in the hand. [`pasted`] has to follow.
    Places(ItemStack),
}

/// `readBlueprint`: whether `player`'s blueprint can be put down.
pub fn paste(host: &dyn Host, player: Option<PlayerRef>, hand: Hand, real: bool) -> Paste {
    let Some(player) = player else { return Paste::No };
    let blueprint = host.living(player.entity()).and_then(|living| living.hand_item(host, hand)).filter(|stack| is(host, stack, BLUEPRINT));
    let Some(blueprint) = blueprint.filter(|_| !is_pasting() && player.entity().is_shift_key_down(host) != Some(true)) else { return Paste::No };
    let Some(data) = blueprint.get(&Copied).filter(|data| text(data, "block").is_some_and(|id| id != "minecraft:air")) else { return Paste::No };
    let item = block(&data).and_then(|block| host.block_key(block.id)).and_then(|key| host.block_item(key));
    let Some(mut dummy) = item.map(ItemStack::of) else { return Paste::Fails };
    if has_fluid(host, player, &data) || !missing(host, player, &data).is_empty() {
        return Paste::Fails;
    }
    if let Some(state) = compound(&data, "blockstate")
        && dummy.set(&Properties, state.clone()).is_err()
    {
        return Paste::Fails;
    }
    PASTING.set(Some(Pasting { player: player.uuid(), hand, blueprint, data, real, at: None }));
    Paste::Places(dummy)
}

/// Tells a player what they miss.
pub fn refuse(host: &mut dyn ServerHost, player: Option<PlayerRef>, hand: Hand) {
    let Some(player) = player else { return };
    let Some(blueprint) = host.living(player.entity()).and_then(|living| living.hand_item(host, hand)) else { return };
    if blueprint.get(&Copied).is_some_and(|data| has_fluid(host, player, &data)) {
        let message = colored(Text::translate("desc.framedblocks.blueprint_cant_place_fluid_camo", vec![]), "red");
        let _ = player.tell(host, message);
        return;
    }
    let missing = blueprint.get(&Copied).map(|data| missing(host, player, &data)).unwrap_or_default();
    if missing.is_empty() {
        return;
    }
    let mut message = Text::translate("desc.framedblocks.blueprint_missing_materials", vec![]);
    for stack in missing {
        message = message.append(Text::literal("\n  - "));
        if let Ok(name) = host.hover_name_text(&stack) {
            message = message.append(name);
        }
    }
    let _ = player.tell(host, message);
}

/// The game is done; the blueprint has to be in the hand again already. Whether something was put down.
pub fn pasted(host: &mut dyn ServerHost) -> bool {
    let Some(pasting) = PASTING.take() else { return false };
    let Some((player, pos)) = host.player(pasting.player).zip(pasting.at) else { return false };
    let Some(level) = player.entity().level(host) else { return true };
    let Some(mut placed) = Placed::at(host, level, pos) else { return true };
    apply(host, &mut placed, &pasting.data);
    if placed.block.id == "framedblocks:framed_collapsible_copycat_block"
        && let Special::Pushed(offsets) = placed.frame.special
    {
        let state = placed.block.with(placed.own, "solid_faces", &bent::solid_faces(offsets).to_string());
        if state != placed.own {
            placed.set_state(host, state);
        }
    }
    if DOORS.contains(&placed.block.id)
        && let Some(upper) = second(&pasting.data).filter(|upper| block(upper).is_some())
        && let Some(mut above) = Placed::at(host, level, [pos[0], pos[1] + 1, pos[2]]).filter(|above| DOORS.contains(&above.block.id))
    {
        apply(host, &mut above, upper);
    }
    if !player.has_infinite_materials(host).unwrap_or(false) {
        consume(host, player, &pasting.data);
    }
    true
}

/// The player's own game is done guessing.
pub fn guessed() {
    PASTING.set(None);
}

/// Puts `block` in the hand, or, with `None`, the blueprint again.
pub fn hold(host: &mut dyn ServerHost, block: Option<ItemStack>) {
    let held = PASTING.with_borrow(|pasting| pasting.as_ref().map(|pasting| (pasting.player, pasting.hand, pasting.blueprint.clone())));
    let Some((player, hand, blueprint)) = held else { return };
    if let Some(player) = host.player(player)
        && let Some(living) = host.living(player.entity())
        && let Err(error) = living.set_hand_item(host, hand, Some(block.unwrap_or(blueprint)))
    {
        say!("[{}] couldn't hold a copied block: {error:?}", crate::ID);
    }
}

/// `applyBlueprintData`.
fn apply(host: &mut dyn ServerHost, placed: &mut Placed, data: &Compound) {
    let mut frame = frame(host, data, placed.frame.special.clone());
    if !placed.block.double() {
        frame.camos[1] = None;
    }
    placed.change(host, |now| *now = frame);
}

/// What was copied. `special`: what its kind of block keeps when nothing was copied of that.
fn frame(host: &dyn Host, data: &Compound, mut special: Special) -> Frame {
    let mut camos = camos(host, data).into_iter();
    let first = camos.next().flatten();
    let second = camos.next().flatten();
    let custom = compound(data, "custom_data");
    let kind = custom.and_then(|custom| text(custom, "type")).unwrap_or_default();
    let value = custom.and_then(|custom| custom.get(&"value".into()));
    match (&mut special, &*kind, value) {
        (Special::Rings(color), "framedblocks:target_color", Some(Tag::String(name))) => {
            if let Some(id) = dye(&name.to_string_lossy()) {
                *color = id;
            }
        }
        (Special::Plant(plant), "framedblocks:potted_flower", Some(Tag::String(id))) if id.to_string_lossy() != "minecraft:air" => {
            *plant = host.block_key(&id.to_string_lossy());
        }
        (Special::Halved(height), "framedblocks:adjustable_double_block", Some(Tag::Int(to))) => *height = *to,
        (Special::Pushed(offsets), "framedblocks:collapsible_copycat_block", Some(Tag::Int(to))) => *offsets = *to,
        (Special::Pushed(offsets), "framedblocks:collapsible_block", Some(Tag::Compound(value))) => {
            if let Some(Tag::Int(to)) = value.get(&"offsets".into()) {
                *offsets = *to;
            }
        }
        _ => {}
    }
    Frame {
        camos: [first, second],
        overlay: text(data, "overlay"),
        glowing: on(data, "glowing"),
        intangible: on(data, "intangible"),
        reinforced: on(data, "reinforced"),
        emissive: on(data, "emissive"),
        special,
    }
}

/// `BlueprintProperty`: which of its two pictures it has.
pub fn is_written(stack: &ItemStack) -> bool {
    stack.get(&Copied).is_some_and(|data| text(&data, "block").is_some_and(|id| id != "minecraft:air"))
}

/// For the picture of what would be put down: the copied block, what is in it, and how its state is.
pub fn copied(host: &dyn Host, stack: &ItemStack) -> Option<(&'static Block, Frame, Vec<(String, String)>)> {
    let data = stack.get(&Copied).filter(|_| is(host, stack, BLUEPRINT))?;
    let block = block(&data)?;
    let mut frame = frame(host, &data, Special::new(block.id));
    // The upper half of a door has its own.
    if DOORS.contains(&block.id)
        && let Some(upper) = second(&data)
    {
        frame.camos[1] = camos(host, upper).into_iter().next().flatten();
    }
    // The original looks for an overlay on the blueprint itself, which never has one.
    frame.overlay = None;
    let state = compound(&data, "blockstate").map(|state| {
        state.keys().filter_map(|name| Some((name.to_string_lossy(), text(state, &name.to_string_lossy())?))).collect()
    });
    Some((block, frame, state.unwrap_or_default()))
}

struct Blueprint;

pub fn register(registrar: &mut dyn Registrar) {
    let key = registrar.item_key(BLUEPRINT);
    registrar.item_part(key, Blueprint);
}

fn put(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, stack: ItemStack) -> InteractionResult {
    if let Some(living) = host.living(player.entity())
        && let Err(error) = living.set_hand_item(host, hand, Some(stack))
    {
        say!("[{}] couldn't change a blueprint: {error:?}", crate::ID);
    }
    // In single player nobody else swings the arm.
    if player.is_singleplayer_owner(host) { InteractionResult::SuccessServer } else { InteractionResult::Success }
}

#[mod_api::horizon_part]
impl ItemPart for Blueprint {
    /// Sneaking, a click in the air empties it.
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let reads: &dyn Host = match &host {
            HostSide::Client(host) => &**host,
            HostSide::Server(host) => &**host,
        };
        let player = reads.player(event.player)?;
        if player.entity().is_shift_key_down(reads) != Some(true) {
            return None;
        }
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let mut stack = event.stack.clone();
        stack.remove(&Copied);
        Some(put(host, player, event.hand, stack))
    }

    /// Sneaking, a click on a block copies it. Putting it down is done by `mixins/paste.rs`, before this.
    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let reads: &dyn Host = match &host {
            HostSide::Client(host) => &**host,
            HostSide::Server(host) => &**host,
        };
        let player = reads.player(event.player)?;
        if player.entity().is_shift_key_down(reads) != Some(true) {
            // The player's own game comes here when it can't be put down.
            return is_written(event.stack).then_some(InteractionResult::Fail);
        }
        let Some(placed) = player.entity().level(reads).and_then(|level| Placed::at(reads, level, event.pos)) else {
            return Some(InteractionResult::Fail);
        };
        let data = copy(reads, &placed);
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let mut stack = event.stack.clone();
        if let Err(error) = stack.set(&Copied, data) {
            say!("[{}] couldn't write on a blueprint: {error:?}", crate::ID);
        }
        Some(put(host, player, event.hand, stack))
    }

    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let data = event.stack.get(&Copied).unwrap_or_default();
        let gold = |key: &str, value: Text| colored(Text::translate(format!("desc.framedblocks.{key}"), vec![value]), "gold");
        let none = || colored(Text::translate("desc.framedblocks.camo_tooltip.block.none", vec![]), "red");
        let named = |id: &str| colored(Text::translate(format!("block.{}", id.replacen(':', ".", 1)), vec![]), "white");
        let Some(block) = block(&data) else {
            line(event, gold("blueprint_block", none()));
            return;
        };
        line(event, gold("blueprint_block", named(block.id)));
        let mut all = camos(host, &data);
        if DOORS.contains(&block.id) {
            all.extend(second(&data).map(|upper| camos(host, upper)).unwrap_or_default());
        }
        let mut names = all.into_iter().map(|camo| camo.and_then(|camo| Some(colored(Text::translate(camo.name(host)?, vec![]), "white"))).unwrap_or_else(none));
        match (names.next(), names.next()) {
            (None, _) => line(event, gold("block.stored_camo", none())),
            (Some(camo), None) => line(event, gold("block.stored_camo", camo)),
            (Some(first), Some(other)) => {
                let both = colored(Text::translate("desc.framedblocks.camo_tooltip.double_camo_separator", vec![first, other]), "gold");
                line(event, gold("block.stored_camo_multi", both));
            }
        }
        let overlay = text(&data, "overlay").map(|id| overlays::name(&id));
        let overlay = overlay.unwrap_or_else(|| colored(Text::translate("desc.framedblocks.blueprint.overlay.none", vec![]), "red"));
        line(event, gold("blueprint.overlay", overlay));
        for (key, name) in ["illuminated", "intangible", "reinforced", "emissive"].into_iter().zip(FLAGS) {
            let (value, color) = if on(&data, name) { ("true", "green") } else { ("false", "red") };
            line(event, gold(&format!("blueprint_{key}"), colored(Text::translate(format!("value.framedblocks.bool.{value}"), vec![]), color)));
        }
    }
}
