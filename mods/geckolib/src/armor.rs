//! Draws armour: `GeoArmorRenderer`. A layer of GeckoLib on everything that wears armour draws it; armour stands, which have no layers in
//! Horizon, are helped by `src/mixins/stand_armor.rs`.
use crate::faces::{self, NO_OVERLAY};
use crate::in_view;
use crate::instances::{Animatable, Instance, Sort};
use crate::item::{self, component, field, own_id};
use crate::pose::{Pose, Snapshot};
use crate::render::{self, Kind, Renderer, Sight};
use crate::render_state::{DataTicket, RenderState, tickets};
use crate::client;
use mod_api::{
    ArmorLayerPass, ArmorLayerSlot, BlockEntityDrawContext, ClientHost, EntityRef, EntityRenderLayer, EntityRenderState, EquipmentSlot,
    HumanoidPart, ItemDisplayContext, ItemKey, ItemStack, LayerTarget, PosedParts, RegisterEntityLayersEvent, StockLayer, Tag,
};
use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

/// `GeoArmorRenderer.CURRENT_SLOT`.
pub const CURRENT_SLOT: DataTicket<EquipmentSlot> = DataTicket::new("geoarmorrenderer_current_slot");
/// `GeoArmorRenderer.IS_GECKOLIB_WEARER`.
pub const IS_GECKOLIB_WEARER: DataTicket<bool> = DataTicket::new("geoarmorrenderer_is_geckolib_wearer");

/// A part of armour, which goes with one part of whoever wears it: `GeoArmorRenderer.ArmorSegment`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Segment {
    Head,
    Chest,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
    LeftFoot,
    RightFoot,
}

/// From where a bone is to where that is on the wearer.
type Moved = fn([f32; 3]) -> [f32; 3];

impl Segment {
    /// `getSegmentsForSlot`.
    pub fn of(slot: EquipmentSlot) -> &'static [Self] {
        match slot {
            EquipmentSlot::Head => &[Self::Head],
            EquipmentSlot::Chest => &[Self::Chest, Self::LeftArm, Self::RightArm],
            EquipmentSlot::Legs => &[Self::LeftLeg, Self::RightLeg],
            EquipmentSlot::Feet => &[Self::LeftFoot, Self::RightFoot],
            _ => &[],
        }
    }
    /// `getBoneNameForSegment`.
    pub fn bone(self) -> &'static str {
        match self {
            Self::Head => "armorHead",
            Self::Chest => "armorBody",
            Self::LeftArm => "armorLeftArm",
            Self::RightArm => "armorRightArm",
            Self::LeftLeg => "armorLeftLeg",
            Self::RightLeg => "armorRightLeg",
            Self::LeftFoot => "armorLeftBoot",
            Self::RightFoot => "armorRightBoot",
        }
    }
    /// The part it moves with, and how far that part's place is from the bone's.
    fn part(self) -> (HumanoidPart, Moved) {
        match self {
            Self::Head => (HumanoidPart::Head, |[x, y, z]| [x, -y, z]),
            Self::Chest => (HumanoidPart::Body, |[x, y, z]| [x, -y, z]),
            Self::LeftArm => (HumanoidPart::LeftArm, |[x, y, z]| [x - 5.0, 2.0 - y, z]),
            Self::RightArm => (HumanoidPart::RightArm, |[x, y, z]| [x + 5.0, 2.0 - y, z]),
            Self::LeftLeg | Self::LeftFoot => (HumanoidPart::LeftLeg, |[x, y, z]| [x - 2.0, 12.0 - y, z]),
            Self::RightLeg | Self::RightFoot => (HumanoidPart::RightLeg, |[x, y, z]| [x + 2.0, 12.0 - y, z]),
        }
    }
}

/// How whoever wears it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wearing {
    pub slot: EquipmentSlot,
    pub parts: PosedParts,
}

impl Wearing {
    /// `adjustModelBonesForRender`: the bones follow the wearer.
    pub(crate) fn dress(&self, segments: &[(Segment, usize)], pose: &mut Pose) {
        for (segment, bone) in segments {
            let (part, place) = segment.part();
            let Some(part) = self.parts.get(part).map(|p| p.pose) else { continue };
            let snapshot = &mut pose.bones[*bone];
            let (rotate, translate) = ([-part.x_rot, -part.y_rot, part.z_rot], place([part.x, part.y, part.z]));
            *snapshot = Snapshot { rotate, translate, ..*snapshot };
        }
    }
}

/// A worn thing, when a mod is asked about it.
pub struct Worn<'a> {
    pub stack: &'a ItemStack,
    pub slot: EquipmentSlot,
    /// `None` when it's only a picture in a window.
    pub wearer: Option<EntityRef>,
}

type LookAt<S> = Box<dyn Fn(&dyn ClientHost, &Worn) -> Option<S> + Send + Sync>;

/// Draws one or more items when they are worn.
pub struct Armor<R: Renderer> {
    renderer: R,
    animatable: Arc<Animatable>,
    look_at: LookAt<R::Of>,
}

trait Drawn: Send + Sync {
    fn look(&self, host: &dyn ClientHost, worn: &Worn) -> Option<Box<dyn Any>>;
    fn draw(&self, piece: &Piece, state: RenderState, kind: Kind, draw: &mut dyn BlockEntityDrawContext);
}

/// One worn thing in this frame.
struct Piece {
    armor: Arc<dyn Drawn>,
    name: String,
    slot: EquipmentSlot,
    look: Box<dyn Any>,
    id: i64,
    colour: u32,
    foil: bool,
    position: Option<[f64; 3]>,
    gecko: bool,
}

struct Known {
    name: String,
    key: Option<ItemKey>,
    armor: Arc<dyn Drawn>,
}

static KNOWN: Mutex<Vec<Known>> = Mutex::new(Vec::new());
static ANY: AtomicBool = AtomicBool::new(false);

fn known() -> MutexGuard<'static, Vec<Known>> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<R: Renderer + 'static> Armor<R> {
    /// From now on the items `names` are drawn by this when they are worn. Register them at the start of the game, for example in
    /// `register_entity_renderers`. `look_at` keeps what the animations and the drawing need of one worn thing.
    pub fn register(
        names: &[&str],
        renderer: R,
        animatable: Animatable,
        look_at: impl Fn(&dyn ClientHost, &Worn) -> Option<R::Of> + Send + Sync + 'static,
    ) {
        let animatable = Arc::new(animatable);
        let armor = Arc::new(Self { renderer, animatable: animatable.clone(), look_at: Box::new(look_at) });
        for name in names {
            animatable.register_as(Sort::Singleton, name);
            known().push(Known { name: (*name).to_owned(), key: None, armor: armor.clone() });
        }
        ANY.store(true, Ordering::Relaxed);
    }
}

impl<R: Renderer + 'static> Drawn for Armor<R> {
    fn look(&self, host: &dyn ClientHost, worn: &Worn) -> Option<Box<dyn Any>> {
        Some(Box::new((self.look_at)(host, worn)?))
    }
    fn draw(&self, piece: &Piece, state: RenderState, kind: Kind, draw: &mut dyn BlockEntityDrawContext) {
        let Some(subject) = piece.look.downcast_ref::<R::Of>() else { return };
        self.animatable.with(&Instance::Singleton(piece.name.clone(), piece.id), ItemDisplayContext::None, |manager| {
            render::render(&self.renderer, subject, manager, state, kind, draw);
        });
    }
}

/// Whether there's any armour to draw at all.
pub fn any() -> bool {
    ANY.load(Ordering::Relaxed)
}
/// Whether GeckoLib draws this item when it's worn, so that the game must not.
pub fn draws(item: &str) -> bool {
    any() && known().iter().any(|k| k.name == item)
}

/// `StackForRender.find`: what GeckoLib has to draw of all this.
fn pieces(host: &dyn ClientHost, wearer: Option<EntityRef>, worn: Vec<(EquipmentSlot, ItemStack)>) -> Vec<Piece> {
    let mut out = Vec::new();
    for (slot, stack) in worn {
        let found = known().iter_mut().find_map(|known| {
            let key = match known.key {
                Some(key) => key,
                None => *known.key.insert(host.item_key(&mod_api::Identifier::parse(&known.name).ok()?)?),
            };
            (key == stack.item()).then(|| (known.name.clone(), known.armor.clone()))
        });
        let Some((name, armor)) = found else { continue };
        if !fits(host, &stack, slot) {
            continue;
        }
        let Some(look) = armor.look(host, &Worn { stack: &stack, slot, wearer }) else { continue };
        let colour = match component(host, &stack, "minecraft:dyed_color") {
            Some(Tag::Int(rgb)) => 0xFF00_0000 | rgb as u32,
            _ => 0xFFFF_FFFF,
        };
        let id = own_id(&stack).map_or_else(
            || {
                // In Java a stack without a number of its own goes by its place in the memory: every worn one apart.
                let id = i64::from(wearer.map_or(0, EntityRef::id) as i32).wrapping_mul(13);
                id.wrapping_mul(id).wrapping_mul(id).wrapping_mul(-(slot as i64 + 1))
            },
            |id| id.wrapping_neg(),
        );
        let foil = component(host, &stack, "minecraft:enchantment_glint_override").as_ref().and_then(item::number);
        out.push(Piece {
            armor,
            name,
            slot,
            look,
            id,
            colour,
            foil: foil.map_or(!stack.enchantments().is_empty(), |foil| foil != 0.0),
            position: wearer.and_then(|w| w.position(host)),
            gecko: wearer.and_then(|w| w.kind(host)).is_some_and(|kind| Animatable::find(Sort::Entity, &kind.id(host).to_string()).is_some()),
        });
    }
    out
}

/// `HumanoidArmorLayer.shouldRender`: it has a look when worn, and is worn where it belongs.
fn fits(host: &dyn ClientHost, stack: &ItemStack, slot: EquipmentSlot) -> bool {
    let Some(Tag::Compound(equippable)) = component(host, stack, "minecraft:equippable") else { return false };
    let name = match slot {
        EquipmentSlot::Head => "head",
        EquipmentSlot::Chest => "chest",
        EquipmentSlot::Legs => "legs",
        EquipmentSlot::Feet => "feet",
        _ => return false,
    };
    let there = matches!(field(&equippable, "slot"), Some(Tag::String(s)) if s.to_string_lossy() == name);
    there && field(&equippable, "asset_id").is_some()
}

type Stacks = Vec<(EquipmentSlot, ItemStack)>;
/// What the game was just about to draw on whom, of what GeckoLib draws. `None` is this player themselves.
static WORN: LazyLock<Mutex<HashMap<Option<u32>, Stacks>>> = LazyLock::new(Mutex::default);

fn worn() -> MutexGuard<'static, HashMap<Option<u32>, Stacks>> {
    WORN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Mods can't ask what somebody else wears, so the change in the game that hides it tells it here.
pub fn wears(who: Option<u32>, stacks: Stacks) {
    let mut worn = worn();
    if stacks.is_empty() {
        worn.remove(&who);
        return;
    }
    // Who's gone isn't said.
    if worn.len() > 512 {
        worn.clear();
    }
    worn.insert(who, stacks);
}

/// The slots, as `HumanoidArmorLayer.submit` goes through them.
pub const SLOTS: [EquipmentSlot; 4] = [EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet, EquipmentSlot::Head];

/// Draws what somebody wears. `draw` is where the model of the wearer is drawn.
fn draw_all(pieces: Vec<Piece>, age: f32, parts: &PosedParts, draw: &mut dyn BlockEntityDrawContext, id: u32) {
    if pieces.is_empty() {
        return;
    }
    let mob = faces::mob(draw, id).unwrap_or_default();
    faces::armor_from_here(draw);
    for piece in pieces {
        let mut state = client::state(draw);
        if let Some(before) = in_view::before(id) {
            state.frame.visible_entities = before;
        }
        state.age = f64::from(age);
        state.instance_id = piece.id;
        state.set(&tickets::PACKED_LIGHT, draw.light());
        state.set(&tickets::PACKED_OVERLAY, NO_OVERLAY);
        state.set(&tickets::IS_MOVING, false);
        state.set(&tickets::HAS_GLINT, piece.foil);
        state.set(&tickets::RENDER_COLOR, piece.colour);
        // The original doesn't ask here whether the player can still see an invisible one.
        state.set(&tickets::SIGHT, Sight { invisible: mob.invisible, invisible_to_player: false, glowing: None });
        state.set(&CURRENT_SLOT, piece.slot);
        state.set(&IS_GECKOLIB_WEARER, piece.gecko);
        if let Some(position) = piece.position {
            state.set(&tickets::POSITION, position);
        }
        draw.push();
        piece.armor.draw(&piece, state, Kind::Armor(Wearing { slot: piece.slot, parts: *parts }), draw);
        draw.pop();
    }
    faces::armor_to_here(draw);
}

/// Draws the armour of an armour stand, which isn't one of the game's mobs.
pub fn draw_stand(worn: Vec<(EquipmentSlot, ItemStack)>, id: u32, age: f32, parts: &PosedParts, draw: &mut dyn BlockEntityDrawContext) {
    let pieces = faces::with_host(draw, move |host| pieces(host, host.entity(id), worn)).unwrap_or_default();
    draw_all(pieces, age, parts, draw, id);
}

struct ArmorLayer;

impl EntityRenderLayer for ArmorLayer {
    fn submit(&self, entity: &EntityRenderState, parts: Option<&PosedParts>, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(parts) = parts else { return Ok(()) };
        let id = entity.id;
        let pieces = faces::with_host(draw, move |host| {
            // The player in their own inventory has no number.
            let wearer = if id == 0 { host.local_player().map(EntityRef::from) } else { host.entity(id) };
            let own = host.local_player().is_some_and(|player| id == 0 || id == EntityRef::from(player).id());
            let worn = {
                let worn = worn();
                worn.get(&Some(id)).or_else(|| worn.get(&None).filter(|_| own)).cloned()
            };
            Some(pieces(host, wearer, worn?))
        });
        let Some(pieces) = pieces.flatten().filter(|p| !p.is_empty()) else { return Ok(()) };
        draw.push();
        draw.model_frame();
        draw_all(pieces, entity.age, parts, draw, id);
        draw.pop();
        Ok(())
    }
}

/// On everything that the game itself draws armour on.
pub(crate) fn layers(event: &mut RegisterEntityLayersEvent<'_>) {
    if !any() {
        return;
    }
    let armor = StockLayer::Armor(ArmorLayerSlot::Chest, ArmorLayerPass::Base);
    let mobs = event.layers.entity_types().into_iter().map(LayerTarget::Entity);
    let players = event.layers.player_models().into_iter().map(LayerTarget::Player);
    let wearers: Vec<_> = mobs.chain(players).filter(|target| event.layers.stock_layers(target).contains(&armor)).collect();
    for target in wearers {
        if let Err(error) = event.layers.add(target, Arc::new(ArmorLayer)) {
            crate::said::say!("No armour can be drawn: {error}");
        }
    }
}
