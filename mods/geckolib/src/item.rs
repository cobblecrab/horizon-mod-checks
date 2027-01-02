//! Draws items: `GeoItemRenderer`. Horizon can only draw an item from flat pieces with a picture, so the model is taken apart into those,
//! in every frame, and `src/game/items.rs` hands them to the game in place of the item's own.
use crate::faces::{Ask, Batch, FULL_BRIGHT, Face, NO_OVERLAY};
use crate::instances::{Animatable, Instance, Sort};
use crate::layers::Thing;
use crate::pose::Matrix;
use crate::render::{self, Kind, Renderer};
use crate::render_state::{DataTicket, Frame, RenderState, tickets};
use crate::render_type::Material;
use mod_api::{
    BlockEntityDrawContext, BlockKey, ClientHost, Compound, EntityTransform, Identifier, ItemDisplayContext, ItemKey, ItemStack, ModelPart,
    SpecialModelPart, SpecialModelRenderer, Tag,
};
use std::any::Any;
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// `GeoItemRenderer.CURRENT_ITEM`: the stack that's drawn.
pub const CURRENT_ITEM: DataTicket<ItemStack> = DataTicket::new("geoitemrenderer_current_item");

/// The light of an item isn't known yet when it's taken apart. This stands for it: brighter than anything that is.
pub const LIGHT_OF_ITEM: u32 = FULL_BRIGHT | 0x0F0F;

type LookAt<S> = Box<dyn Fn(&dyn ClientHost, &ItemStack) -> Option<S> + Send + Sync>;
type Look = Box<dyn Any + Send + Sync>;

/// Draws one item. Its item model says `"type": "geckolib:geckolib"`, as for the original.
pub struct Items<R: Renderer> {
    renderer: R,
    animatable: Arc<Animatable>,
    look_at: LookAt<R::Of>,
}

trait Drawn: Send + Sync {
    fn look(&self, host: &dyn ClientHost, stack: &ItemStack) -> Option<Look>;
    fn draw(&self, facts: &Facts, state: RenderState, display: ItemDisplayContext, draw: &mut Apart);
}

/// What was known about a stack when the game asked for it.
struct Facts {
    item: Arc<dyn Drawn>,
    stack: ItemStack,
    name: String,
    look: Look,
    id: i64,
    enchanted: bool,
    stackable: bool,
    use_duration: i32,
    max_damage: i32,
    wears: bool,
}

/// An item, its key once the game knows it, and what draws it.
type Registered = (Identifier, Option<ItemKey>, Arc<dyn Drawn>);
static ITEMS: Mutex<Vec<Registered>> = Mutex::new(Vec::new());
/// The last number, and the stacks with theirs.
type Asked = (i32, VecDeque<(i32, Arc<Facts>)>);
/// The stacks the game asked for not long ago, by number. The number goes along with an empty piece, as a colour that isn't used.
static ASKED: Mutex<Asked> = Mutex::new((0, VecDeque::new()));
const ASKED_ROOM: usize = 4096;
/// The first colour of our empty piece.
const MARK: i32 = i32::from_be_bytes(*b"GECK");

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<R: Renderer + 'static> Items<R>
where
    R::Of: Send + Sync + 'static,
{
    /// From now on the item `name` is drawn by this. `look_at` keeps what the animations and the drawing need of a stack.
    pub fn register(
        name: &str,
        renderer: R,
        animatable: Animatable,
        look_at: impl Fn(&dyn ClientHost, &ItemStack) -> Option<R::Of> + Send + Sync + 'static,
    ) {
        let Ok(id) = Identifier::parse(name) else {
            crate::said::say!("{name} can't be the name of an item");
            return;
        };
        let animatable = animatable.register(Sort::Singleton, name);
        let item = Arc::new(Self { renderer, animatable, look_at: Box::new(look_at) });
        lock(&ITEMS).push((id, None, item));
    }
}

impl<R: Renderer + 'static> Drawn for Items<R>
where
    R::Of: Send + Sync + 'static,
{
    fn look(&self, host: &dyn ClientHost, stack: &ItemStack) -> Option<Look> {
        Some(Box::new((self.look_at)(host, stack)?))
    }
    fn draw(&self, facts: &Facts, state: RenderState, display: ItemDisplayContext, draw: &mut Apart) {
        let Some(subject) = facts.look.downcast_ref::<R::Of>() else { return };
        let instance = Instance::Singleton(facts.name.clone(), facts.id);
        self.animatable.with(&instance, display, |manager| {
            manager.set_data(&tickets::ITEM_RENDER_PERSPECTIVE, display);
            render::render(&self.renderer, subject, manager, state, Kind::Object, draw);
        });
    }
}

/// The number a stack got from GeckoLib, when it has one.
pub(crate) fn own_id(stack: &ItemStack) -> Option<i64> {
    match field(stack.components()?.as_nbt(), STACK_ID)? {
        Tag::Long(id) => Some(*id),
        Tag::Int(id) => Some((*id).into()),
        _ => None,
    }
}
/// `GeoItem.getId`. In Java a stack without a number of its own goes by its place in the memory; here by what's in it.
pub fn id_of(stack: &ItemStack) -> i64 {
    own_id(stack).unwrap_or_else(|| {
        let mut hash = DefaultHasher::new();
        stack.item().hash(&mut hash);
        stack.damage().hash(&mut hash);
        format!("{:?}", stack.components()).hash(&mut hash);
        hash.finish() as i64
    })
}
/// `GeoItem.getOrAssignId`: gives the stack a number of its own if it has none, so that it moves apart from others that are the same.
/// Put the stack back where it was afterwards. Only on the server.
pub fn get_or_assign_id(stack: &mut ItemStack) -> i64 {
    own_id(stack).unwrap_or_else(|| {
        let id = crate::stack_ids::next();
        let patch: Compound = [(STACK_ID.into(), Tag::Long(id))].into_iter().collect();
        if let Err(error) = stack.apply_components(&patch) {
            crate::said::say!("A stack can't have a number: {error:?}");
        }
        id
    })
}
/// `areComponentsMatchingIgnoringGeckoLibId`.
pub(crate) fn same_but_for_id(a: &ItemStack, b: &ItemStack) -> bool {
    if a.item() != b.item() || a.damage() != b.damage() || (own_id(a), own_id(b)) == (None, None) {
        return false;
    }
    let rest = |stack: &ItemStack| {
        let mut rest = stack.components().map(|c| c.as_nbt().clone()).unwrap_or_default();
        rest.remove(&STACK_ID.into());
        rest
    };
    rest(a) == rest(b)
}
/// The component that keeps a stack's own number.
pub const STACK_ID: &str = "geckolib:stack_animatable_id";

/// What the game asks in every frame for a stack whose item model is ours.
pub(crate) struct Special;

impl SpecialModelRenderer for Special {
    fn extract(&self, host: &dyn ClientHost, stack: &ItemStack, _: &Tag) -> Result<Vec<SpecialModelPart>, String> {
        let found = lock(&ITEMS).iter_mut().find_map(|(name, key, item)| {
            let key = match key {
                Some(key) => *key,
                None => *key.insert(host.item_key(name)?),
            };
            (key == stack.item()).then(|| (name.to_string(), item.clone()))
        });
        let Some((name, item)) = found else { return Ok(Vec::new()) };
        let Some(look) = item.look(host, stack) else { return Ok(Vec::new()) };
        let own = |name: &str| component(host, stack, name);
        let max_damage = own("minecraft:max_damage").as_ref().and_then(number).unwrap_or(0.0) as i32;
        // `ItemStack.isDamageableItem`
        let wears = max_damage > 0 && own("minecraft:unbreakable").is_none();
        let most = own("minecraft:max_stack_size").as_ref().and_then(number).unwrap_or(1.0) as i32;
        let eaten = match own("minecraft:consumable") {
            Some(Tag::Compound(c)) => Some(field(&c, "consume_seconds").and_then(number).unwrap_or(1.6)),
            _ => None,
        };
        let facts = Facts {
            item,
            name,
            look,
            id: id_of(stack),
            enchanted: !stack.enchantments().is_empty(),
            // `ItemStack.isStackable`: what's damaged can't be.
            stackable: most > 1 && !(wears && stack.damage() > 0),
            use_duration: match eaten {
                Some(seconds) => (seconds as f32 * 20.0) as i32,
                None if own("minecraft:blocks_attacks").or_else(|| own("minecraft:kinetic_weapon")).is_some() => 72000,
                None => 0,
            },
            max_damage,
            wears,
            stack: stack.clone(),
        };
        let mut asked = lock(&ASKED);
        asked.0 = asked.0.wrapping_add(1);
        let id = asked.0;
        if asked.1.len() >= ASKED_ROOM {
            asked.1.pop_front();
        }
        asked.1.push_back((id, Arc::new(facts)));
        let mut part = SpecialModelPart::new("geckolib:item/none");
        part.tints = vec![MARK as u32, id as u32];
        Ok(vec![part])
    }
}

/// `ItemStack.get`: a component of a stack, or else of its item.
pub(crate) fn component(host: &dyn ClientHost, stack: &ItemStack, component: &str) -> Option<Tag> {
    let patch = stack.components().map(|c| c.as_nbt());
    match patch.and_then(|patch| field(patch, component)) {
        Some(tag) => Some(tag.clone()),
        None if patch.is_some_and(|patch| field(patch, &format!("!{component}")).is_some()) => None,
        None => host.item_default_component(stack.item(), component),
    }
}
pub(crate) fn field<'a>(all: &'a Compound, name: &str) -> Option<&'a Tag> {
    all.iter().find(|(key, _)| key.to_string_lossy() == name).map(|(_, tag)| tag)
}
pub(crate) fn number(tag: &Tag) -> Option<f64> {
    Some(match tag {
        Tag::Byte(v) => f64::from(*v),
        Tag::Short(v) => f64::from(*v),
        Tag::Int(v) => f64::from(*v),
        Tag::Long(v) => *v as f64,
        Tag::Float(v) => f32::from_bits(*v).into(),
        Tag::Double(v) => f64::from_bits(*v),
        _ => return None,
    })
}

/// A piece of an item that's taken apart.
pub enum Piece {
    /// Faces that look the same way: up, once they are turned by `turn`.
    Faces { turn: [[f32; 3]; 3], faces: Vec<Face>, batch: Batch },
    Thing { place: Matrix, thing: Thing },
}

/// Whether there's anything to do at all.
pub fn any() -> bool {
    !lock(&ITEMS).is_empty()
}

/// The pieces of the item whose empty piece has these colours. `None` for a piece of something else.
///
/// `lit` is the direction from which a face in the inventory gets all the light there is.
pub fn pieces(tints: &[i32], display: ItemDisplayContext, frame: Frame, lit: [f32; 3]) -> Option<Vec<Piece>> {
    let [MARK, id] = *tints else { return None };
    let facts = lock(&ASKED).1.iter().rev().find(|(i, _)| *i == id).map(|(_, facts)| facts.clone());
    let Some(facts) = facts else { return Some(Vec::new()) };
    let mut state = RenderState {
        frame,
        age: frame.current_tick,
        partial_tick: frame.partial_tick,
        instance_id: facts.id,
        ..RenderState::default()
    };
    state.set(&tickets::PACKED_LIGHT, LIGHT_OF_ITEM);
    state.set(&tickets::PACKED_OVERLAY, NO_OVERLAY);
    state.set(&tickets::IS_MOVING, false);
    state.set(&CURRENT_ITEM, facts.stack.clone());
    state.set(&tickets::ITEM_RENDER_PERSPECTIVE, display);
    state.set(&tickets::IS_ENCHANTED, facts.enchanted);
    state.set(&tickets::IS_STACKABLE, facts.stackable);
    state.set(&tickets::MAX_USE_DURATION, facts.use_duration);
    state.set(&tickets::MAX_DURABILITY, facts.max_damage);
    let left = if facts.wears { facts.max_damage - facts.stack.damage() as i32 } else { 1 };
    state.set(&tickets::REMAINING_DURABILITY, left);
    let mut draw = Apart { frame, places: vec![Matrix::IDENTITY], light: LIGHT_OF_ITEM, lit: (display == ItemDisplayContext::Gui).then(|| unit(lit)), pieces: Vec::new() };
    facts.item.draw(&facts, state, display, &mut draw);
    Some(draw.pieces)
}

/// Takes along what's drawn, instead of drawing it.
struct Apart {
    frame: Frame,
    places: Vec<Matrix>,
    light: u32,
    /// Only in the inventory. Elsewhere a shining piece is drawn without light.
    lit: Option<[f32; 3]>,
    pieces: Vec<Piece>,
}

impl Apart {
    fn place(&mut self) -> &mut Matrix {
        if self.places.is_empty() {
            self.places.push(Matrix::IDENTITY);
        }
        let last = self.places.len() - 1;
        &mut self.places[last]
    }
    fn faces(&mut self, batch: Batch) {
        let place = *self.place();
        let both = !matches!(batch.material, Material::CutoutCull | Material::TranslucentCull);
        let shines = matches!(batch.material, Material::Eyes | Material::EnergySwirl { .. });
        // Kept apart, because they have to be drawn from far to near.
        let alone = !shines && !matches!(batch.material, Material::Cutout | Material::CutoutCull | Material::Outline);
        let lit = self.lit.filter(|_| shines);
        type Side = ([i32; 3], [[f32; 3]; 3], Vec<Face>);
        let mut by_direction: Vec<Side> = Vec::new();
        let mut add = |face: Face| {
            let up = lit.unwrap_or_else(|| unit(face.normal));
            // So that it always ends up in front of the piece it lies on, also when it is turned another way than that.
            let out = if shines { unit(face.normal).map(|v| v / 4096.0) } else { [0.0; 3] };
            let key = up.map(|v| (v * 4096.0).round() as i32);
            let at = by_direction.iter().position(|(k, ..)| *k == key && !alone).unwrap_or_else(|| {
                by_direction.push((key, turn_up_to(up), Vec::new()));
                by_direction.len() - 1
            });
            let (_, turn, faces) = &mut by_direction[at];
            // Turned back, because the piece as a whole is turned.
            let corners = face.corners.map(|c| [c[0] + out[0], c[1] + out[1], c[2] + out[2]]).map(|c| turn.map(|axis| axis[0] * c[0] + axis[1] * c[1] + axis[2] * c[2]));
            faces.push(Face { corners, ..face });
        };
        for face in &batch.faces {
            let face = Face { corners: face.corners.map(|c| place.point(c)), normal: place.normal(face.normal), ..*face };
            face.pieces(|face| {
                add(face);
                if both {
                    // The game only shows a face of an item from the front.
                    let turned = |[a, b, c, d]: [[f32; 3]; 4]| [d, c, b, a];
                    let [a, b, c, d] = face.uv;
                    add(Face { corners: turned(face.corners), uv: [d, c, b, a], normal: face.normal.map(|v| -v) });
                }
            });
        }
        let look = Batch { faces: Vec::new(), ..batch };
        let pieces = by_direction.into_iter().map(|(_, turn, faces)| Piece::Faces { turn, faces, batch: look.clone() });
        self.pieces.extend(pieces);
    }
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = v.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length > 0.0 { v.map(|v| v / length) } else { [0.0, 1.0, 0.0] }
}
/// Three axes, the second of which is `up`.
fn turn_up_to(up: [f32; 3]) -> [[f32; 3]; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let aside = if up[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let front = unit(cross(aside, up));
    [cross(up, front), up, front]
}

impl BlockEntityDrawContext for Apart {
    fn push(&mut self) {
        let place = *self.place();
        self.places.push(place);
    }
    fn pop(&mut self) {
        self.places.pop();
    }
    fn translate(&mut self, by: [f32; 3]) {
        self.place().translate(by);
    }
    fn rotate_about(&mut self, axis: [f32; 3], degrees: f32, pivot: [f32; 3]) {
        let place = self.place();
        place.translate(pivot);
        *place = place.then(&Matrix::around(unit(axis), degrees.to_radians()));
        place.translate(pivot.map(|v| -v));
    }
    fn scale(&mut self, by: [f32; 3]) {
        self.place().scale(by);
    }
    fn keep(&mut self) {}
    fn partial(&self) -> f32 {
        self.frame.partial_tick
    }
    fn game_time(&self) -> i64 {
        self.frame.game_time
    }
    fn animation_time(&self) -> f64 {
        self.frame.current_tick
    }
    fn light(&self) -> u32 {
        self.light
    }
    fn set_light(&mut self, light: u32) {
        self.light = light;
    }
    fn set_glint(&mut self, _: bool) {}
    fn set_shade(&mut self, _: bool) {}
    fn unlit(&mut self, _: bool) {}
    fn model_frame(&mut self) -> bool {
        false
    }
    fn entity_transform(&self) -> Option<EntityTransform> {
        None
    }
    fn item(&mut self, stack: &ItemStack, display: ItemDisplayContext, owner_yaw: Option<f32>, seed: i32) -> bool {
        let place = *self.place();
        self.pieces.push(Piece::Thing { place, thing: Thing::Item { stack: stack.clone(), display, owner_yaw, seed, holder: None } });
        true
    }
    fn block(&mut self, block: BlockKey, properties: &[(&str, &str)]) -> bool {
        let place = *self.place();
        let properties = properties.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        self.pieces.push(Piece::Thing { place, thing: Thing::Block { block, properties } });
        true
    }
    fn model_part(&mut self, _: &ModelPart, _: &str, _: u32) -> bool {
        match crate::faces::take() {
            Some(Ask::Draw(batch)) => self.faces(batch),
            Some(Ask::Enter(place)) => *self.place() = self.place().then(&place),
            Some(Ask::Frame) => crate::faces::answer(self.frame),
            Some(Ask::Item { stack, display, holder }) => {
                let place = *self.place();
                self.pieces.push(Piece::Thing { place, thing: Thing::held_item(stack, display, holder) });
            }
            _ => return false,
        }
        true
    }
}
