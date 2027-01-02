//! Draws mobs and everything else that isn't a block: `GeoEntityRenderer`.
use crate::client;
use crate::faces::{self, MobNow, Overlay};
use crate::in_view;
use crate::instances::{Animatable, Instance, Sort};
use crate::pose::Matrix;
use crate::render::{self, Kind, Renderer, Sight};
use crate::render_state::{RenderState, tickets};
use mod_api::{
    BlockEntityDrawContext, ClientHost, Direction, EntityOutlineEvent, EntityRef, EntityRenderState, EntityRenderStateModifier, EntityRenderStateValues,
    EntityRenderer, EntityTransform, ItemDisplayContext, LivingRenderState, Pose,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

/// How a mob stands: what `GeoEntityRenderer.adjustRenderPose` looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    /// `None` for what isn't alive, such as an arrow.
    pub living: Option<LivingRenderState>,
    /// The size its `minecraft:scale` gives it.
    pub scale: f32,
    /// Of its eyes when it stands, and of the whole mob.
    pub eye_height: f32,
    pub height: f32,
    /// How long it has been here, in ticks. What a mod does with `RenderState::age` doesn't change it.
    pub age: f64,
    /// It flies ahead with a Riptide trident.
    pub spinning: bool,
    /// `Renderer::death_rotation`.
    pub(crate) death_rotation: f32,
    /// `Renderer::directional`.
    pub(crate) directional: bool,
}

impl Stance {
    pub(crate) fn turn(&self, state: &RenderState, place: &mut Matrix) {
        if self.directional {
            place.rotate_zyx([0.0, state.get_or(&tickets::ENTITY_YAW, 0.0).to_radians(), 0.0]);
            place.rotate_zyx([state.get_or(&tickets::ENTITY_PITCH, 0.0).to_radians(), 0.0, 0.0]);
            place.translate([0.0, 0.01, 0.0]);
            return;
        }
        let sleeping = state.get(&tickets::ENTITY_POSE) == Some(&Pose::Sleeping);
        let bed = self.living.and_then(|l| l.bed_orientation);
        if let Some(bed) = bed.filter(|_| sleeping) {
            let (x, z) = step(bed);
            let eyes = self.eye_height - 0.1;
            place.translate([-x * eyes, 0.0, -z * eyes]);
        }
        let mut turn = |axis: usize, degrees: f32| {
            let mut angles = [0.0; 3];
            angles[axis] = degrees.to_radians();
            place.rotate_zyx(angles);
        };
        let (x, y, z) = (0, 1, 2);
        let mut yaw = state.get_or(&tickets::ENTITY_BODY_YAW, 0.0);
        if state.get_or(&tickets::IS_SHAKING, false) {
            yaw += ((self.age * 3.25).cos() * std::f64::consts::PI * f64::from(0.4_f32)) as f32;
        }
        if !sleeping {
            turn(y, 180.0 - yaw);
        }
        if let Some(living) = self.living {
            if living.death_time > 0.0 {
                turn(z, ((living.death_time - 1.0) / 20.0 * 1.6).sqrt().min(1.0) * self.death_rotation);
            } else if self.spinning {
                turn(x, -90.0 - living.x_rot);
                turn(y, self.age as f32 * -75.0);
            } else if sleeping {
                turn(y, bed.map_or(yaw, bed_angle));
                turn(z, self.death_rotation);
                turn(y, 270.0);
            } else if living.is_upside_down {
                place.translate([0.0, (self.height + 0.1) / self.scale, 0.0]);
                place.rotate_zyx([0.0, 0.0, std::f32::consts::PI]);
            }
        }
        place.translate([0.0, 0.01, 0.0]);
    }
}

fn step(direction: Direction) -> (f32, f32) {
    match direction {
        Direction::North => (0.0, -1.0),
        Direction::South => (0.0, 1.0),
        Direction::West => (-1.0, 0.0),
        Direction::East => (1.0, 0.0),
        _ => (0.0, 0.0),
    }
}
/// `MiscUtil.getDirectionAngle`.
fn bed_angle(direction: Direction) -> f32 {
    match direction {
        Direction::South => 90.0,
        Direction::North => 270.0,
        Direction::East => 180.0,
        _ => 0.0,
    }
}

/// The colours of the mobs that glow in this frame.
static GLOWING: Mutex<BTreeMap<u32, u32>> = Mutex::new(BTreeMap::new());

/// One that nobody can see gets a white line from the `Glowing` effect, not one in the colour of its team. The original draws no line
/// around the others, by mistake: ours does (B37).
pub(crate) fn outline(host: &dyn ClientHost, event: &mut EntityOutlineEvent<'_>) {
    let Some(colour) = *event.outline else { return };
    if [Sort::Entity, Sort::Replaced].into_iter().all(|sort| Animatable::find(sort, event.kind).is_none()) {
        return;
    }
    let mut glowing = GLOWING.lock().unwrap_or_else(PoisonError::into_inner);
    if glowing.len() > 512 {
        glowing.clear();
    }
    glowing.insert(event.entity_id, colour);
    let hidden = host.entity(event.entity_id).zip(host.local_player()).and_then(|(entity, player)| host.entity_is_invisible_to(entity, player));
    if hidden == Some(true) {
        *event.outline = Some(0xFF_FFFF);
    }
}

/// `EntityRendererMixin.modifyMaxNameplateDistance`: from how far the name of a mob can be read, in blocks.
pub const NAME_DISTANCE: f64 = 256.0;
/// The mobs it counts for. Not one that only got another look: the original forgets those.
pub fn kinds() -> Vec<String> {
    Animatable::names(Sort::Entity)
}

/// What is asked of the mob itself, before it's drawn.
type LookAt<S> = Box<dyn Fn(&dyn ClientHost, EntityRef) -> Option<S> + Send + Sync>;

/// Draws all mobs of one type. Give it to the game in both `register_entity_renderers` and `register_entity_render_state_modifiers`.
pub struct Entities<R: Renderer> {
    renderer: R,
    animatable: Arc<Animatable>,
    sort: Sort,
    look_at: LookAt<R::Of>,
    seen: Mutex<HashMap<u32, Seen<R::Of>>>,
}

struct Seen<S> {
    entity: EntityRef,
    subject: S,
    velocity: [f64; 3],
    block: [i32; 3],
    invisible_to_player: bool,
    /// A living thing it sits on.
    vehicle: Option<u32>,
}

impl<R: Renderer> Entities<R>
where
    R::Of: Send,
{
    /// `kind` is the entity type. `look_at` keeps what the animations and the drawing need of one mob; it's asked in every frame.
    pub fn new(
        kind: &str,
        renderer: R,
        animatable: Animatable,
        look_at: impl Fn(&dyn ClientHost, EntityRef) -> Option<R::Of> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Self::made(Sort::Entity, kind, renderer, animatable, Box::new(look_at))
    }
    /// `GeoReplacedEntityRenderer`: gives a mob of the game, or of another mod, another look. `kind` is that mob.
    pub fn replace(
        kind: &str,
        renderer: R,
        animatable: Animatable,
        look_at: impl Fn(&dyn ClientHost, EntityRef) -> Option<R::Of> + Send + Sync + 'static,
    ) -> Arc<Self> {
        crate::shadow::set(kind, renderer.shadow());
        Self::made(Sort::Replaced, kind, renderer, animatable, Box::new(look_at))
    }
    fn made(sort: Sort, kind: &str, renderer: R, animatable: Animatable, look_at: LookAt<R::Of>) -> Arc<Self> {
        let animatable = animatable.register(sort, kind);
        Arc::new(Self { renderer, animatable, sort, look_at, seen: Mutex::default() })
    }
}

impl<R: Renderer + 'static> EntityRenderStateModifier for Entities<R>
where
    R::Of: Send,
{
    fn modify(&self, host: &dyn ClientHost, entity: EntityRef, _: &mut EntityRenderStateValues) -> Result<(), String> {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(subject) = (self.look_at)(host, entity) else {
            seen.remove(&entity.id());
            return Ok(());
        };
        // What was drawn long ago is gone or far away.
        if seen.len() > 512 {
            seen.retain(|_, s| s.entity.position(host).is_some());
        }
        let hidden = host.local_player().and_then(|player| host.entity_is_invisible_to(entity, player));
        let vehicle = entity.vehicle(host).filter(|v| host.living(*v).is_some());
        seen.insert(entity.id(), Seen {
            entity,
            subject,
            velocity: entity.velocity(host).unwrap_or_default(),
            block: entity.position(host).unwrap_or_default().map(|v| v.floor() as i32),
            invisible_to_player: hidden.unwrap_or(false),
            vehicle: vehicle.map(EntityRef::id),
        });
        Ok(())
    }
}

impl<R: Renderer + 'static> EntityRenderer for Entities<R>
where
    R::Of: Send,
{
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        // Taken out, so that nothing is locked while the mod draws.
        let Some(seen) = self.seen.lock().unwrap_or_else(PoisonError::into_inner).remove(&entity.id) else { return Ok(()) };
        let mut state = client::state(draw);
        if let Some(before) = in_view::before(entity.id) {
            state.frame.visible_entities = before;
        }
        let mob = faces::mob(draw, entity.id);
        let stance = seen.fill(&mut state, entity, mob, draw, self.renderer.motion_threshold(), self.renderer.directional());
        if self.renderer.holds()
            && let Some(held) = faces::held(draw, entity.id)
        {
            state.set(&tickets::HELD, held);
        }
        let instance = if self.sort == Sort::Replaced { Instance::Replaced(seen.entity) } else { Instance::Entity(seen.entity) };
        self.animatable.with(&instance, ItemDisplayContext::None, |manager| {
            render::render(&self.renderer, &seen.subject, manager, state, Kind::Entity(stance), draw);
        });
        // A mirror or a second view may ask for the same mob again in this frame.
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).entry(entity.id).or_insert(seen);
        Ok(())
    }
}

impl<S> Seen<S> {
    /// `captureDefaultRenderState`.
    fn fill(
        &self,
        state: &mut RenderState,
        entity: &EntityRenderState,
        mob: Option<MobNow>,
        draw: &mut dyn BlockEntityDrawContext,
        threshold: f32,
        directional: bool,
    ) -> Stance {
        let place = draw.entity_transform();
        state.age = f64::from(entity.age);
        state.instance_id = entity.id.into();
        state.set(&tickets::PACKED_LIGHT, draw.light());
        state.set(&tickets::VELOCITY, self.velocity);
        state.set(&tickets::BLOCKPOS, self.block);
        if let Some(EntityTransform { position, .. }) = place {
            state.set(&tickets::POSITION, position);
        }
        let now = mob.unwrap_or_default();
        state.set(&tickets::SPRINTING, now.sprinting);
        state.set(&tickets::IS_CROUCHING, now.crouching);
        state.set(&tickets::IS_SHAKING, now.shaking);
        state.set(&tickets::INVISIBLE_TO_PLAYER, now.invisible && self.invisible_to_player);
        let glowing = GLOWING.lock().unwrap_or_else(PoisonError::into_inner).remove(&entity.id);
        let sight = Sight { invisible: now.invisible, invisible_to_player: self.invisible_to_player, glowing };
        state.set(&tickets::SIGHT, sight);
        let hurt = entity.living.is_some_and(|l| l.has_red_overlay);
        state.set(&tickets::PACKED_OVERLAY, if hurt { Overlay::Hurt.packed() } else { faces::NO_OVERLAY });
        if let Some(living) = entity.living {
            state.set(&tickets::IS_MOVING, now.walk_speed >= threshold);
            state.set(&tickets::SWINGING_ARM, now.swinging);
            state.set(&tickets::IS_DEAD_OR_DYING, now.dead);
            state.set(&tickets::ENTITY_POSE, living.pose);
            state.set(&tickets::ENTITY_PITCH, living.x_rot);
            state.set(&tickets::ENTITY_YAW, living.y_rot);
            state.set(&tickets::ENTITY_BODY_YAW, living.body_rot);
        } else {
            let speed: f64 = self.velocity.iter().map(|v| v * v).sum();
            state.set(&tickets::IS_MOVING, speed >= f64::from(threshold));
            let own = || place.map_or(entity.yaw, |p| p.rotation[0]);
            let yaw = match self.vehicle.filter(|_| !directional).and_then(|vehicle| faces::mob(draw, vehicle)) {
                Some(vehicle) => sitting(vehicle.body_yaw),
                None if directional => own() + 180.0,
                None => own(),
            };
            state.set(&tickets::ENTITY_POSE, Pose::Standing);
            state.set(&tickets::ENTITY_PITCH, entity.pitch);
            state.set(&tickets::ENTITY_YAW, yaw);
            state.set(&tickets::ENTITY_BODY_YAW, yaw);
        }
        Stance {
            living: entity.living,
            scale: entity.living.map_or(1.0, |l| l.scale),
            eye_height: now.eye_height,
            height: now.height,
            age: f64::from(entity.age),
            spinning: now.spinning,
            death_rotation: 90.0,
            directional,
        }
    }
}

/// `calculateYRot` of something that sits on a mob and has no head to turn.
fn sitting(vehicle: f32) -> f32 {
    let mut turned = (-vehicle + 180.0).rem_euclid(360.0) - 180.0;
    turned = turned.clamp(-85.0, 85.0);
    if turned.abs() > 50.0 { -vehicle + turned * 0.2 } else { -vehicle }
}
