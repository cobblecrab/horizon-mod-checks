//! A fluid inside a frame: the original's `FluidCamoContainer`, `FluidCamoContent` and `FluidCamoContainerFactory`.
//!
//! To the rest of this mod it is a camo of the block that the fluid is in the world, so what the game says of that block is mostly right.
//! What isn't, and how it looks, is here.
use crate::camo::Camo;
use crate::cut::Dir;
use crate::draw::game::{Face, Facts, Game, Model, Tint};
use crate::entity::{in_tag, is};

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use mod_api::{
    BlockKey, BlockMetadata, BlockState, ClientHost, Compound, FluidDefinition, FluidKey, FluidResource, FluidStack, Hand, Host, HostBlockStates, HostFluidStates,
    HostTransaction, ITEM_FLUIDS, ItemPlace, ItemStack, PlayerRef, ServerHost, Tag,
};

pub const FLUID: &str = "framedblocks:fluid";
const BUCKET: u32 = 1000;
const FLOWS: &str = "flow_dir";
/// `ValueOrders.FACING`.
const ORDER: [Dir; 6] = [Dir::Down, Dir::Up, Dir::North, Dir::East, Dir::South, Dir::West];

/// A fluid of the game or of a mod.
#[derive(Clone, Debug)]
struct Known {
    id: String,
    /// The block it is in the world; air for one that is only in tanks.
    state: BlockState,
    skin: Option<Skin>,
}

/// How it looks: the texture that stands still, the one that flows, and its colour.
#[derive(Clone, Debug)]
struct Skin {
    still: String,
    flows: String,
    tint: Option<Tint>,
    see_through: bool,
    glows: bool,
}

#[derive(Default)]
struct All {
    list: Vec<Known>,
    blocks: HashSet<BlockKey>,
}

static ALL: RwLock<Option<All>> = RwLock::new(None);

fn with<T>(id: &str, take: impl FnOnce(usize, &Known) -> T) -> Option<T> {
    let all = ALL.read().unwrap_or_else(|e| e.into_inner());
    let (at, known) = all.as_ref()?.list.iter().enumerate().find(|(_, known)| known.id == id)?;
    Some(take(at, known))
}

/// The standing kind of a flowing fluid of the game. Horizon knows no flowing ones by name, but a command can save one in a frame.
fn still(id: &str) -> String {
    id.replacen("minecraft:flowing_", "minecraft:", 1)
}

fn key_of(host: &(impl Host + ?Sized), id: &str) -> Option<FluidKey> {
    host.fluid_key(id).or_else(|| host.fluid_key(&still(id)))
}

/// Remembers the fluid `id`, if there is one. This also runs while a world loads, when nobody may ask for a fluid by its name.
fn learn(host: &dyn Host, id: &str, key: impl FnOnce() -> Option<FluidKey>) {
    if with(id, |_, _| ()).is_some() {
        return;
    }
    let Some(key) = key().filter(|_| id != "minecraft:empty") else { return };
    // A fluid of the world has a block of the same name, which the flowing kind shares.
    let block = match host.fluid_states().definition(key) {
        Some(FluidDefinition::World { .. }) => host.block_key(&still(id)),
        Some(_) => None,
        None => return,
    };
    let block = block.or_else(|| host.block_key("minecraft:air"));
    let Some(state) = block.and_then(|block| host.block_state_default(block)) else { return };
    let mut all = ALL.write().unwrap_or_else(|e| e.into_inner());
    let all = all.get_or_insert_default();
    if all.list.iter().all(|known| known.id != id) {
        all.list.push(Known { id: id.into(), state, skin: None });
        all.blocks.insert(state.block());
    }
}

/// The fluids in all buckets, once.
pub fn know(host: &dyn Host) {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Acquire) {
        return;
    }
    for item in host.item_keys() {
        if let Some(fluid) = host.bucket_fluid(item) {
            learn(host, &fluid.id(host), || Some(fluid));
        }
    }
    DONE.store(true, Ordering::Release);
}

/// How they look, in a player's own game.
pub fn on_client(host: &dyn ClientHost) {
    know(host);
    let unseen = |all: &All| all.list.iter().filter(|known| known.skin.is_none()).map(|known| known.id.clone()).collect::<Vec<_>>();
    let unseen = ALL.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(unseen).unwrap_or_default();
    for id in unseen {
        let Some(look) = key_of(host, &id).and_then(|key| host.fluid_look(&FluidStack::new(key, BUCKET))) else { continue };
        let water = still(&id) == "minecraft:water";
        let color = look.tint & 0xFF_FFFF;
        let skin = Skin {
            flows: flowing(&look.sprite),
            tint: if water { Some(Tint::Water) } else { (color != 0xFF_FFFF).then_some(Tint::Fixed(color)) },
            see_through: look.sprite != "block/lava_still",
            still: look.sprite,
            glows: look.light == 15,
        };
        if let Some(known) = ALL.write().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|all| all.list.iter_mut().find(|known| known.id == id)) {
            known.skin = Some(skin);
        }
        crate::draw::game::changed();
    }
}

/// The crumbs of the fluid `id` (`FluidSpriteParticle`): their picture, their colour or the block whose colour they have, and whether they
/// glow.
pub fn crumb(id: &str) -> Option<(String, Result<u32, BlockState>, bool)> {
    let (state, skin) = with(id, |_, known| known.skin.clone().map(|skin| (known.state, skin)))??;
    let color = match skin.tint {
        Some(Tint::Fixed(color)) => Ok(color),
        Some(_) => Err(state),
        None => Ok(0xFF_FFFF),
    };
    Some((skin.still, color, skin.glows))
}

/// Horizon tells only the still texture. The game's own fluids flow in one of their own.
pub fn flowing(still: &str) -> String {
    match still {
        "block/water_still" | "block/lava_still" => still.replace("still", "flow"),
        still => still.into(),
    }
}

/// Whether a camo of `block` is a fluid.
pub fn is_one(block: BlockKey) -> bool {
    ALL.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|all| all.blocks.contains(&block))
}

/// What a block in a frame sounds like: a fluid like wet grass.
pub fn sounds_as(host: impl FnOnce(&str) -> Option<BlockKey>, block: BlockKey) -> BlockKey {
    if is_one(block) { host("minecraft:seagrass").unwrap_or(block) } else { block }
}

fn text(tag: &Compound, name: &str) -> Option<String> {
    if let Some(Tag::String(text)) = tag.get(&name.into()) { Some(text.to_string_lossy()) } else { None }
}

/// The fluid of a saved camo of this kind, learned if it is new.
pub fn learn_saved(host: &dyn Host, tag: &Tag) {
    if let Tag::Compound(parts) = tag
        && is_saved(tag)
        && let Some(id) = text(parts, "fluid")
    {
        learn(host, &full(&id), || key_of(host, &full(&id)));
    }
}

/// Whether a saved camo is a fluid.
pub fn is_saved(tag: &Tag) -> bool {
    matches!(tag, Tag::Compound(tag) if text(tag, "type").is_some_and(|kind| kind == FLUID))
}

fn full(id: &str) -> String {
    if id.contains(':') { id.into() } else { format!("minecraft:{id}") }
}

fn made(id: &str, state: BlockState, flows: Dir) -> Camo {
    let mut data: Compound = [("fluid".into(), Tag::String(id.into()))].into();
    // Down is what it is without a word.
    if flows != Dir::Down {
        data.insert(FLOWS.into(), Tag::String(flows.name().into()));
    }
    Camo { kind: FLUID.into(), state, data }
}

pub fn read(tag: &Compound) -> Option<Camo> {
    let id = full(&text(tag, "fluid")?);
    let flows = text(tag, FLOWS).and_then(|name| Dir::ALL.into_iter().find(|dir| dir.name() == name)).unwrap_or(Dir::Down);
    with(&id, |_, known| made(&id, known.state, flows))
}

fn around(flows: Dir, quarters: usize) -> Dir {
    const AROUND: [Dir; 4] = [Dir::North, Dir::East, Dir::South, Dir::West];
    AROUND.iter().position(|dir| *dir == flows).map_or(flows, |at| AROUND[(at + quarters) % 4])
}

/// A saved one, mirrored along an axis (0 for x, 2 for z) and then turned to the right.
pub fn turn_saved(saved: &mut Compound, mirror: Option<usize>, quarters: usize) {
    let Some(flows) = text(saved, FLOWS).and_then(|name| Dir::ALL.into_iter().find(|dir| dir.name() == name)) else { return };
    let flows = if mirror == Some(flows.axis()) { flows.opposite() } else { flows };
    saved.insert(FLOWS.into(), Tag::String(around(flows, quarters).name().into()));
}

impl Camo {
    /// The fluid it is.
    pub fn fluid(&self) -> Option<String> {
        if &*self.kind == FLUID { text(&self.data, "fluid") } else { None }
    }

    fn flows(&self) -> Dir {
        let name = text(&self.data, FLOWS).unwrap_or_default();
        Dir::ALL.into_iter().find(|dir| dir.name() == name).unwrap_or(Dir::Down)
    }

    /// `rotateCamo` of a fluid.
    pub fn flowing_on(&self) -> Option<Self> {
        let at = ORDER.iter().position(|dir| *dir == self.flows())?;
        Some(made(&self.fluid()?, self.state, ORDER[(at + 1) % ORDER.len()]))
    }

    /// `adjustForCarrierRotation` of a fluid: `quarters` times to the right.
    pub fn flowing_around(&self, quarters: usize) -> Option<Self> {
        Some(made(&self.fluid()?, self.state, around(self.flows(), quarters)))
    }

    /// The words for what is inside.
    pub fn name(&self, host: &dyn Host) -> Option<String> {
        if let Some(id) = self.fluid() {
            return host.fluid_states().type_properties(key_of(host, &id)?).map(|kind| kind.description_id);
        }
        host.block_states().name(self.state.block()).ok().map(|id| format!("block.{}", id.replace([':', '/'], ".")))
    }

    /// Its number for the drawing: the block's own, or one of [`Fluids`].
    pub fn number(&self, game: &dyn Game) -> u32 {
        let fluid = self.fluid().and_then(|id| with(&id, |at, _| at as u32));
        fluid.map_or_else(|| game.number(self.state), |at| FIRST | (self.flows() as u32) << 16 | at)
    }
}

// What puts it in and takes it out

/// `Capabilities.Fluid.ITEM`: whether `stack` can hold a fluid. Horizon counts bottles too, which NeoForge 26.1 doesn't.
pub fn holds_fluids(host: &dyn Host, stack: &ItemStack) -> bool {
    is(host, stack, "minecraft:bucket")
        || host.bucket_fluid(stack.item()).is_some()
        || (ITEM_FLUIDS.covers(host, stack.item()) && !["minecraft:glass_bottle", "minecraft:potion"].iter().any(|bottle| is(host, stack, bottle)))
}

pub fn allowed(host: &dyn Host, id: &str) -> bool {
    host.fluid_in_tag(id, "framedblocks:blacklisted") != Some(true)
}

/// What a bucket makes of a frame. `None`: an empty one, or something that only the world can look into.
pub fn in_bucket(host: &dyn Host, stack: &ItemStack) -> Option<Camo> {
    let id = host.bucket_fluid(stack.item())?.id(host);
    learn(host, &id, || host.fluid_key(&id));
    with(&id, |_, known| made(&id, known.state, Dir::Down)).filter(|_| allowed(host, &id))
}

/// Whether [`fill`] could do something, as far as the player's own game knows.
pub fn may_fill(host: &dyn Host, stack: &ItemStack) -> bool {
    if is(host, stack, "minecraft:bucket") {
        return false;
    }
    host.bucket_fluid(stack.item()).is_none() || in_bucket(host, stack).is_some()
}

/// `ResourceCamoContainerFactory.applyCamo`: what comes out of what the player holds. `takes`: a bucket of it has to leave there.
pub fn fill(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, takes: bool) -> Option<Camo> {
    let place = ItemPlace::PlayerHand { player: player.uuid(), hand };
    let handler = place.capability(host, &ITEM_FLUIDS)?;
    for at in 0..handler.size(host) {
        let Some(fluid) = handler.resource(host, at).filter(|fluid| !fluid.to_stack(1).has_components()) else { continue };
        let Some(id) = fluid.fluid().key().map(|key| key.id(host)).filter(|id| allowed(host, id)) else { continue };
        learn(host, &id, || host.fluid_key(&id));
        if takes {
            let took = host.transaction(|host, tx| if handler.extract(host, tx, at, &fluid, BUCKET) == BUCKET { Ok(()) } else { Err(()) });
            if took.is_err() {
                continue;
            }
        }
        return with(&id, |_, known| made(&id, known.state, Dir::Down));
    }
    None
}

/// `removeCamo`: whether what the player holds can take `camo`. `gives`: a bucket of it goes in there.
pub fn drain(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, camo: &Camo, gives: bool) -> bool {
    let place = ItemPlace::PlayerHand { player: player.uuid(), hand };
    let Some(handler) = place.capability(host, &ITEM_FLUIDS) else { return false };
    let Some(key) = camo.fluid().and_then(|id| host.fluid_key(&id)) else { return false };
    let fluid = FluidResource::of(&FluidStack::new(key, 1));
    let fits = |host: &mut dyn ServerHost, at| handler.is_valid(host, at, &fluid) && handler.resource(host, at).is_none_or(|there| there == fluid);
    if !(0..handler.size(host)).any(|at| fits(host, at)) {
        return false;
    }
    if !gives {
        return true;
    }
    // NeoForge shares a fluid evenly over a stack. A stack of buckets fills one of them instead (`PORT.md`, B86).
    let whole = host.living(player.entity()).and_then(|living| living.hand_item(host, hand));
    let Some(whole) = whole else { return false };
    let count = if whole.item().id(host) == "minecraft:bucket" { 1 } else { whole.count().max(1) };
    let share = BUCKET / count;
    if share * count != BUCKET {
        return false;
    }
    let hold = |host: &mut dyn ServerHost, stack: ItemStack| {
        if let Some(living) = host.living(player.entity())
            && let Err(error) = living.set_hand_item(host, hand, Some(stack))
        {
            say!("[{}] couldn't change what a hand holds: {error:?}", crate::ID);
        }
    };
    if count > 1 {
        let mut one = whole.clone();
        if one.set_count(1).is_err() {
            return false;
        }
        hold(host, one);
    }
    let put = host.transaction(|host, tx| {
        let mut left = share;
        for at in 0..handler.size(host) {
            left -= handler.insert(host, tx, at, &fluid, left).min(left);
        }
        if left == 0 { Ok(()) } else { Err(()) }
    });
    if count > 1 {
        let filled = host.living(player.entity()).and_then(|living| living.hand_item(host, hand));
        let all = filled.filter(|_| put.is_ok()).and_then(|mut stack| stack.set_count(count).ok().map(|_| stack));
        hold(host, all.unwrap_or(whole));
    }
    put.is_ok()
}

/// The same as far as the player's own game knows.
pub fn may_drain(host: &dyn Host, stack: &ItemStack, camo: &Camo, gives: bool) -> bool {
    match host.bucket_fluid(stack.item()) {
        Some(there) => !gives && Some(there) == camo.fluid().and_then(|id| host.fluid_key(&id)),
        None => true,
    }
}

/// `ResourceCamoCraftingHandler`: what an item makes of a frame in a crafting grid, and what is left of it.
pub fn in_crafting(host: &dyn Host, stack: &ItemStack) -> Option<Camo> {
    if in_tag(host, stack, "framedblocks:crafting_blocked_fluid_containers") { None } else { in_bucket(host, stack) }
}

// How it looks

/// Numbers from here on are fluids, with the side they flow to and their place in the list.
const FIRST: u32 = 1 << 30;

/// The game, with fluids as if they were blocks.
pub struct Fluids(pub Arc<dyn Game>);

fn at(number: u32) -> Option<(Known, Dir)> {
    if number & FIRST == 0 {
        return None;
    }
    let all = ALL.read().unwrap_or_else(|e| e.into_inner());
    let known = all.as_ref()?.list.get((number & 0xFFFF) as usize)?.clone();
    Some((known, Dir::ALL[(number >> 16 & 7) as usize]))
}

impl Fluids {
    fn plain(&self, number: u32) -> u32 {
        at(number).map_or(number, |(known, _)| self.0.number(known.state))
    }
}

impl Game for Fluids {
    fn number(&self, state: BlockState) -> u32 {
        self.0.number(state)
    }

    fn state(&self, number: u32) -> BlockState {
        self.0.state(self.plain(number))
    }

    fn facts(&self, number: u32) -> Facts {
        match at(number) {
            Some((known, _)) => {
                let block = self.0.facts(self.0.number(known.state));
                Facts { shade: 1.0, solid: false, occludes: false, emissive: false, full: false, permeable: true, ..block }
            }
            None => self.0.facts(number),
        }
    }

    fn metadata(&self) -> &dyn BlockMetadata {
        self.0.metadata()
    }

    fn models(&self, state: u32, pos: [i32; 3], out: &mut Vec<u32>) {
        if state & FIRST == 0 { self.0.models(state, pos, out) } else { out.push(state) }
    }

    fn model(&self, number: u32) -> Model {
        if number & FIRST == 0 {
            return self.0.model(number);
        }
        let Some((Known { skin: Some(skin), .. }, flows)) = at(number) else { return Model::default() };
        let Some(sprites) = self.0.sprite_number(&skin.still).zip(self.0.sprite_number(&skin.flows)) else { return Model::default() };
        cube(&skin, sprites, flows)
    }

    fn own_model(&self, name: &str) -> Option<u32> {
        self.0.own_model(name)
    }

    fn shows(&self, own: u32, neighbour: u32, side: Dir) -> bool {
        self.0.shows(self.plain(own), self.plain(neighbour), side)
    }

    fn skips(&self, own: u32, neighbour: u32, side: Dir) -> bool {
        // `isOccludedBy`: only by the same one that flows to the same side.
        if own & FIRST != 0 { own == neighbour } else { self.0.skips(own, self.plain(neighbour), side) }
    }

    fn cutout_leaves(&self) -> bool {
        self.0.cutout_leaves()
    }

    fn tint(&self, state: u32, index: i32) -> Option<Tint> {
        if state & FIRST == 0 { self.0.tint(state, index) } else { at(state)?.0.skin?.tint }
    }

    fn sprite(&self, number: u32) -> Option<&str> {
        self.0.sprite(number)
    }

    fn particle(&self, state: u32) -> Option<String> {
        if state & FIRST == 0 { self.0.particle(state) } else { Some(at(state)?.0.skin?.still) }
    }

    fn sprite_number(&self, name: &str) -> Option<u32> {
        self.0.sprite_number(name)
    }
}

/// Whether nothing of a fluid shows beside `by`. `None`: neither of them is one.
pub fn hides(own: u32, by: u32) -> Option<bool> {
    if own & FIRST != 0 { Some(own == by) } else { (by & FIRST != 0).then_some(false) }
}

/// The corners of a side of a block, in the game's order.
pub fn corners(side: Dir) -> [[f32; 3]; 4] {
    match side {
        Dir::Down => [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]],
        Dir::Up => [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
        Dir::North => [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        Dir::South => [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]],
        Dir::West => [[0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
        Dir::East => [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
    }
}

/// `BlockModelRotation` as `ResourceCubeModel` picks it: a column that flows down, turned to flow to `flows`.
fn turn(flows: Dir, at: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = at.map(|v| v - 0.5);
    let turned = match flows {
        Dir::Down => [x, y, z],
        Dir::Up => [x, -y, -z],
        Dir::North => [x, -z, y],
        Dir::South => [x, z, -y],
        // On its side to the south, and then a quarter to the right or to the left.
        Dir::West => [y, z, x],
        Dir::East => [-y, z, -x],
    };
    turned.map(|v| v + 0.5)
}

/// `resource/fluid_column` and `resource/cube_all_tinted` with their textures in them.
fn cube(skin: &Skin, (still, flowing): (u32, u32), flows: Dir) -> Model {
    let faces = Dir::ALL.map(|side| {
        let ends = side.axis() == 1;
        let far = if ends || still == flowing { 1.0 } else { 0.5 };
        let uvs = [[0.0, 0.0], [0.0, far], [far, far], [far, 0.0]];
        let there = corners(side).map(|at| turn(flows, at));
        let facing = Dir::ALL.into_iter().find(|dir| there.iter().all(|at| at[dir.axis()] == if dir.positive() { 1.0 } else { 0.0 })).unwrap_or(side);
        // The corners go in the order of the side it is on now.
        let positions = corners(facing);
        let uvs = positions.map(|at| there.iter().position(|corner| *corner == at).map_or([0.0; 2], |corner| uvs[corner]));
        Face {
            positions,
            uvs,
            facing,
            cull: Some(facing),
            tint: if skin.tint.is_some() { 0 } else { -1 },
            shade: true,
            shaded_as: None,
            light: [0, 0],
            color: None,
            smooth: None,
            sprite: if ends { still } else { flowing },
            translucent: skin.see_through,
            opaque: !skin.see_through,
        }
    });
    Model { smooth: true, faces: faces.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fluid_flows_to_its_side() {
        let skin = Skin { still: String::new(), flows: String::new(), tint: None, see_through: true, glows: false };
        for flows in Dir::ALL {
            let model = cube(&skin, (1, 2), flows);
            let ends: Vec<Dir> = model.faces.iter().filter(|face| face.sprite == 1).map(|face| face.facing).collect();
            assert_eq!(ends.len(), 2, "{flows:?}");
            assert!(ends.iter().all(|end| end.axis() == flows.axis()), "{flows:?}: {ends:?}");
            // On a side the texture runs down, and that is where it flows.
            for face in model.faces.iter().filter(|face| face.sprite == 2) {
                for (at, uv) in face.positions.iter().zip(face.uvs) {
                    let end = at[flows.axis()] == if flows.positive() { 1.0 } else { 0.0 };
                    assert_eq!(uv[1], if end { 0.5 } else { 0.0 }, "{flows:?} {:?}", face.facing);
                }
            }
        }
    }
}
