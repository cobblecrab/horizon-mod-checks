//! The tank: sixteen buckets of one fluid. The original's `FramedTankBlockEntity`, `TankFluidResourceHandler` and `FramedTankRenderer`.
use crate::camo::Camo;
use crate::draw::item::{Drawn, Kept, whole};
use crate::draw::{game, store};
use crate::entity::{Placed, is};
use crate::moving::{Quad, lit};
use crate::tables::{Block, tables};
use crate::{fluid, states, tools};

use mod_api::{
    BlockClick, BlockEntityPart, BlockEntitySubmitEvent, BlockSide, BlockState, ClientHost, ComponentId, Compound, Components, FLUIDS, FluidResource, FluidStack, Hand, Host, HostBlockStates, HostFluidStates, ITEM_FLUIDS, ItemComponentFluidTank,
    InteractionResult, Registrar, ResourceHandler, ServerHost, Tag, Text, Transaction, fluid_util,
};

pub const TANK: &str = "framedblocks:framed_tank";
/// Where it is saved, and what an item keeps it as.
pub const FLUID: &str = "fluid";
pub const CONTENTS: &str = "framedblocks:tank_contents";
const BUCKET: u32 = 1000;
const CAPACITY: u32 = 16 * BUCKET;
/// How far the fluid stays away from the sides.
const OFF: f32 = 0.01;

pub fn is_tank(block: &Block) -> bool {
    block.id == TANK
}

pub fn holds(state: BlockState) -> bool {
    states::known(state).is_some_and(|(number, _)| is_tank(&tables().blocks[usize::from(number)]))
}

pub fn register(registrar: &mut dyn Registrar) {
    let block = registrar.block_key(TANK);
    registrar.block_capability(&FLUIDS, &block, |host, at, _, _| {
        host.block_entity(at.level, at.pos)?;
        Some(Box::new(Tank { at }))
    });
    // The item is a container too: a tank in the hand gives its water to a tank, to a frame, or to another mod's pipes.
    let contents = ComponentId::new(CONTENTS).expect("a good name");
    registrar.item_capability(&ITEM_FLUIDS, TANK, move |_, place| {
        Some(Box::new(ItemComponentFluidTank::new(place.clone(), contents.clone(), CAPACITY)))
    });
}

/// `FluidStack.OPTIONAL_CODEC`. `None`: nothing, or something that isn't there any more.
fn read(host: &dyn Host, tag: &Tag) -> Option<FluidStack> {
    let Tag::Compound(tag) = tag else { return None };
    let Some(Tag::String(id)) = tag.get(&"id".into()) else { return None };
    let amount = match tag.get(&"amount".into()) {
        Some(Tag::Int(amount)) => u32::try_from(*amount).ok().filter(|amount| *amount > 0)?,
        _ => return None,
    };
    let mut stack = FluidStack::new(host.fluid_key(&id.to_string_lossy())?, amount);
    if let Some(Tag::Compound(parts)) = tag.get(&"components".into()) {
        stack.components = Some(Box::new(Components::from(parts.clone())));
    }
    Some(stack)
}

fn write(host: &dyn Host, stack: Option<&FluidStack>) -> Tag {
    let mut tag = Compound::new();
    if let Some((stack, id)) = stack.filter(|stack| stack.amount > 0).and_then(|stack| Some((stack, stack.key()?.id(host)))) {
        tag.insert("id".into(), Tag::String(id.as_str().into()));
        tag.insert("amount".into(), Tag::Int(stack.amount as i32));
        if let Some(parts) = stack.components.as_deref().filter(|_| stack.has_components()) {
            tag.insert("components".into(), Tag::Compound(parts.as_nbt().clone()));
        }
    }
    Tag::Compound(tag)
}

/// The tank at a place in a world.
struct Tank {
    at: BlockSide,
}

impl Tank {
    fn held(&self, host: &dyn ServerHost) -> Option<FluidStack> {
        let data = host.block_entity(self.at.level, self.at.pos)?.data(host)?;
        read(host, data.get(&FLUID.into())?)
    }

    /// The game puts it back when the exchange falls through, and tells the comparators and the players.
    fn hold(&self, host: &mut dyn ServerHost, stack: Option<&FluidStack>) -> bool {
        let Some(entity) = host.block_entity(self.at.level, self.at.pos) else { return false };
        let Some(mut data) = entity.data(host) else { return false };
        data.insert(FLUID.into(), write(host, stack));
        entity.replace_data(host, data).is_ok()
    }
}

impl ResourceHandler<FluidResource> for Tank {
    fn size(&self, _: &mut dyn ServerHost) -> usize {
        1
    }

    fn resource(&self, host: &mut dyn ServerHost, index: usize) -> Option<FluidResource> {
        self.held(host).filter(|_| index == 0).map(|held| FluidResource::of(&held))
    }

    fn amount(&self, host: &mut dyn ServerHost, index: usize) -> u32 {
        self.held(host).filter(|_| index == 0).map_or(0, |held| held.amount)
    }

    fn capacity(&self, _: &mut dyn ServerHost, index: usize, _: &FluidResource) -> u32 {
        if index == 0 { CAPACITY } else { 0 }
    }

    fn insert(&self, host: &mut dyn ServerHost, _: &Transaction, index: usize, resource: &FluidResource, amount: u32) -> u32 {
        let held = self.held(host);
        if index != 0 || held.as_ref().is_some_and(|held| !resource.matches(held)) || resource.fluid().key().is_none() {
            return 0;
        }
        let now = held.map_or(0, |held| held.amount);
        let went = amount.min(CAPACITY.saturating_sub(now));
        if went > 0 && self.hold(host, Some(&resource.to_stack(now + went))) { went } else { 0 }
    }

    fn extract(&self, host: &mut dyn ServerHost, _: &Transaction, index: usize, resource: &FluidResource, amount: u32) -> u32 {
        let Some(held) = self.held(host).filter(|held| index == 0 && resource.matches(held)) else { return 0 };
        let came = amount.min(held.amount);
        if came > 0 && self.hold(host, Some(&held.with_amount(held.amount - came))) { came } else { 0 }
    }
}

/// `handleTankInteraction`.
pub fn click(host: &mut dyn ServerHost, placed: &Placed, player: mod_api::PlayerRef, hand: Hand) -> InteractionResult {
    // `Contents`-less bottles: Horizon lets them take a third of a bucket, NeoForge 26.1 doesn't.
    let bottle = host.living(player.entity()).and_then(|living| living.hand_item(host, hand));
    if bottle.is_some_and(|stack| !fluid::holds_fluids(host, &stack)) {
        return InteractionResult::TryWithEmptyHand;
    }
    if fluid_util::interact_with_fluid_handler(host, player, hand, placed.level, placed.pos, None) {
        tools::swings(host, player.uuid())
    } else {
        InteractionResult::TryWithEmptyHand
    }
}

/// `ResourceHandlerUtil.getRedstoneSignalFromResourceHandler`.
pub fn signal(saved: &Compound) -> i32 {
    let amount = match saved.get(&FLUID.into()) {
        Some(Tag::Compound(held)) => held.get(&"amount".into()),
        _ => None,
    };
    let Some(Tag::Int(amount)) = amount else { return 0 };
    let full = (*amount as f32 / CAPACITY as f32).min(1.0);
    (full * 14.0).floor() as i32 + i32::from(full > 0.0)
}

/// What the item has in it goes in the tank that was put down.
pub fn fill(host: &mut dyn ServerHost, placed: &Placed, stack: &mod_api::ItemStack) {
    let Some(contents) = stack.components().and_then(|parts| parts.as_nbt().get(&CONTENTS.into()).cloned()) else { return };
    if is_tank(placed.block)
        && let Some(entity) = host.block_entity(placed.level, placed.pos)
        && let Some(mut data) = entity.data(host)
    {
        data.insert(FLUID.into(), contents);
        let mut data = Tag::Compound(data);
        crate::entity::as_read(TANK, &mut data);
        if let Tag::Compound(data) = data {
            let _ = entity.replace_data(host, data);
        }
    }
}

/// The player's own game: a bucket that will be filled or emptied isn't used on what's behind the tank.
pub fn predict(host: &dyn ClientHost, click: &BlockClick<'_>) -> Option<InteractionResult> {
    let level = host.player(click.player)?.entity().level(host)?;
    if !holds(level.block_state(host, click.pos)?) {
        return None;
    }
    let data = host.block_entity(level, click.pos)?.data(host)?;
    let held = data.get(&FLUID.into()).and_then(|tag| read(host, tag));
    let item = click.stack?.item();
    let moves = if is(host, click.stack?, "minecraft:bucket") {
        held.is_some_and(|held| held.amount >= BUCKET)
    } else {
        let of = |id: &str| host.fluid_bucket(id) == Some(item);
        match held.as_ref().and_then(FluidStack::key) {
            Some(key) => of(&key.id(host)) && held.is_some_and(|held| held.amount <= CAPACITY - BUCKET),
            None => item.id(host).ends_with("bucket") && !["minecraft:milk_bucket", "minecraft:powder_snow_bucket"].contains(&item.id(host).as_str()),
        }
    };
    moves.then_some(InteractionResult::Success)
}

/// `FramedTankBlockItem.appendHoverText`.
pub fn told(host: &dyn ClientHost, stack: &mod_api::ItemStack) -> Text {
    let held = stack.components().and_then(|parts| read(host, parts.as_nbt().get(&CONTENTS.into())?));
    let name = match held.and_then(|held| host.fluid_states().type_properties(held.key()?)) {
        Some(kind) => tools::colored(Text::translate(kind.description_id, vec![]), "white"),
        None => tools::italic(Text::translate("desc.framedblocks.block.fluid_tank.contents.empty", vec![])),
    };
    tools::colored(Text::translate("desc.framedblocks.block.fluid_tank.contents", vec![name]), "gold")
}

/// How a fluid looks: the side textures first, then the upper and lower one.
struct Look {
    sprites: [String; 2],
    color: u32,
    light: u8,
}

impl Look {
    fn of(host: &dyn ClientHost, fluid: &FluidStack) -> Option<Self> {
        let look = host.fluid_look(fluid)?;
        let flow = fluid::flowing(&look.sprite);
        let light = fluid.key().and_then(|key| host.fluid_states().type_properties(key)).map_or(look.light, |kind| kind.light_level);
        Some(Self { sprites: [flow, look.sprite], color: look.tint, light })
    }

    /// Only lava has nothing see-through.
    fn see_through(&self) -> bool {
        self.sprites[1] != "block/lava_still"
    }
}

/// The sides of the fluid: the corners from the upper left on, the part of the texture, and which of the two it is.
fn sides(amount: u32, same: bool) -> Vec<([[f32; 3]; 4], [[f32; 2]; 4], usize)> {
    let (low, far) = (OFF, 1.0 - OFF);
    let high = (amount as f32 / CAPACITY as f32).clamp(OFF, 1.0 - OFF);
    // A flowing texture is four times as big, and shows a quarter of itself.
    let part = |[u0, v0, u1, v1]: [f32; 4]| [[u0, v0], [u0, v1], [u1, v1], [u1, v0]];
    let side = if same { part([low, 1.0 - high, far, far]) } else { part([low, 0.5 * (1.0 - high), 0.5 - OFF, 0.5 - OFF]) };
    let flat = part([low, low, far, far]);
    vec![
        ([[far, high, low], [far, low, low], [low, low, low], [low, high, low]], side, 0),
        ([[low, high, far], [low, low, far], [far, low, far], [far, high, far]], side, 0),
        ([[low, high, low], [low, low, low], [low, low, far], [low, high, far]], side, 0),
        ([[far, high, far], [far, low, far], [far, low, low], [far, high, low]], side, 0),
        ([[low, low, far], [low, low, low], [far, low, low], [far, low, far]], flat, 1),
        ([[low, high, low], [low, high, far], [far, high, far], [far, high, low]], flat, 1),
    ]
}

/// What is seen of it in an item.
pub fn on_item(host: &dyn ClientHost, number: u16, kept: Kept<'_>) -> Vec<Drawn> {
    let block = &tables().blocks[usize::from(number)];
    let shown = || {
        let fluid = read(host, kept.fluid.filter(|_| is_tank(block))?)?;
        let camo = match kept.camos {
            Some(Tag::List(camos)) => camos.iter().next().and_then(|camo| Camo::of(host, camo)),
            _ => None,
        };
        if camo.is_some_and(|camo| host.block_states().is_solid_render(camo.state) == Some(true)) {
            return None;
        }
        let look = Look::of(host, &fluid)?;
        let drawn = sides(fluid.amount, look.sprites[0] == look.sprites[1]).into_iter().map(|(corners, uvs, which)| {
            let mut drawn = whole(corners, uvs, &look.sprites[which]);
            (drawn.color, drawn.face.translucent, drawn.face.light) = (look.color, look.see_through(), [look.light, 0]);
            drawn
        });
        Some(drawn.collect())
    };
    shown().unwrap_or_default()
}

/// Draws the fluid while the block in the tank doesn't hide it.
pub struct Contents;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Contents {}

#[mod_api::horizon_part]
impl BlockEntityPart for Contents {
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let hidden = states::known(event.state).is_none_or(|(number, own)| tables().blocks[usize::from(number)].is(own, "solid"));
        if hidden || store::get(event.pos).is_none() {
            return;
        }
        let Some(fluid) = event.entity.nbt.get(&FLUID.into()).and_then(|tag| read(host, tag)) else { return };
        let Some((game, _)) = game::game() else { return };
        let Some(look) = Look::of(host, &fluid) else { return };
        let draw = &mut *event.draw;
        let around = draw.light();
        let light = lit(around, [look.light, 0]);
        draw.set_shade(look.light == 0);
        for (corners, uvs, which) in sides(fluid.amount, look.sprites[0] == look.sprites[1]) {
            let quad = Quad { corners, uvs, color: look.color, light };
            if !look.see_through() {
                quad.solid(draw, &look.sprites[which]);
            } else if let Some(sprite) = game.sprite_number(&look.sprites[which]) {
                quad.see_through(event.pos, sprite);
            }
        }
        draw.set_shade(true);
        draw.set_light(around);
    }
}
