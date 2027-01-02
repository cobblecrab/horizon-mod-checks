//! Starts and stops animations from the server: `GeckoLibNetworking` and its twelve messages.
use crate::instances::{Act, Animatable, Instance, Sort};
use crate::raw_animation::{LoopType, RawAnimation, RawStage};
use crate::said::say;
use mod_api::{ClientHost, EntityRef, IPayloadContext, LevelRef, PayloadCodec, PayloadId, PayloadSendError, Registrar, ServerHost, ToClient, VarInt, VarLong};
use std::sync::{Mutex, OnceLock, PoisonError};

/// The thing whose animation it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// `GeoBlockEntity`.
    Block(LevelRef, [i32; 3]),
    /// `GeoEntity`.
    Entity(EntityRef),
    /// `GeoReplacedEntity`.
    Replaced(EntityRef),
    /// `SingletonGeoAnimatable`: an item or armour. `name` is what it was registered under, which for an item is its id. `id` comes from
    /// `item::get_or_assign_id`; when it's worn, it's `-id`. Everybody who sees `near` sees the animation.
    Singleton { name: String, id: i64, near: EntityRef },
}

/// What it should do.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// `triggerAnim`. No controller: the first one that knows this animation.
    Trigger { controller: Option<String>, animation: String },
    /// `stopTriggeredAnim`. No animation: whichever was triggered.
    StopTriggered { controller: Option<String>, animation: Option<String> },
    /// `StatelessAnimatable.playAnimation`: needs no controller.
    Play(RawAnimation),
    /// `StatelessAnimatable.stopAnimation`: `RawAnimation::key` says the name.
    StopPlaying(String),
}

impl Order {
    pub fn trigger(controller: Option<&str>, animation: &str) -> Self {
        Self::Trigger { controller: controller.map(str::to_owned), animation: animation.to_owned() }
    }
    pub fn stop_triggered(controller: Option<&str>, animation: Option<&str>) -> Self {
        Self::StopTriggered { controller: controller.map(str::to_owned), animation: animation.map(str::to_owned) }
    }
}

impl Target {
    /// On the server: tells it to everybody who can see the thing.
    pub fn send(&self, host: &mut dyn ServerHost, order: &Order) -> Result<(), PayloadSendError> {
        let Some(ways) = WAYS.get() else { return Err(PayloadSendError::StaleEpoch) };
        ways.send(host, self, order)
    }
    /// In the player's own game: does it here and now, and nobody else sees it.
    pub fn act(&self, host: &dyn ClientHost, order: &Order) {
        let found = match self {
            Self::Block(level, pos) => host.block_entity_identity(*level, *pos).and_then(|block| {
                let kind = block.kind(host)?.id(host);
                Some((Animatable::find(Sort::Block, &kind)?, Instance::Block(block)))
            }),
            Self::Entity(entity) => entity.kind(host).and_then(|kind| {
                Some((Animatable::find(Sort::Entity, &kind.id(host).to_string())?, Instance::Entity(*entity)))
            }),
            Self::Replaced(entity) => entity.kind(host).and_then(|kind| {
                Some((Animatable::find(Sort::Replaced, &kind.id(host).to_string())?, Instance::Replaced(*entity)))
            }),
            Self::Singleton { name, id, .. } => singleton(name, *id),
        };
        if let Some((animatable, instance)) = found {
            animatable.act(&instance, act(host, order));
        }
    }
}

fn singleton(name: &str, id: i64) -> Option<(std::sync::Arc<Animatable>, Instance)> {
    let found = Animatable::find(Sort::Singleton, name);
    if found.is_none() {
        say!("Attempting to retrieve unregistered synced animatable! ({name})");
    }
    Some((found?, Instance::Singleton(name.to_owned(), id)))
}

/// The part of a tick that had passed in the last frame.
static PARTIAL: Mutex<f32> = Mutex::new(0.0);

pub(crate) fn frame(partial: f32) {
    *PARTIAL.lock().unwrap_or_else(PoisonError::into_inner) = partial;
}

fn act(host: &dyn ClientHost, order: &Order) -> Act {
    match order.clone() {
        Order::Trigger { controller, animation } => {
            let ticks = host.client_session().client_level().and_then(|level| level.game_time(host)).unwrap_or(0);
            let now = ticks as f64 + f64::from(*PARTIAL.lock().unwrap_or_else(PoisonError::into_inner));
            Act::Trigger { controller, animation, now }
        }
        Order::StopTriggered { controller, animation } => Act::StopTriggered { controller, animation },
        Order::Play(animation) => Act::Play(animation),
        Order::StopPlaying(name) => Act::StopPlaying(name),
    }
}

// How it travels. The names and what's in them are those of the original.

/// `BlockPos.asLong`.
#[derive(Clone, Copy, Debug, PartialEq, PayloadCodec)]
struct Pos(i64);

impl Pos {
    fn of([x, y, z]: [i32; 3]) -> Self {
        let (x, y, z) = (i64::from(x) & 0x3FF_FFFF, i64::from(y) & 0xFFF, i64::from(z) & 0x3FF_FFFF);
        Self(x << 38 | z << 12 | y)
    }
    fn place(self) -> [i32; 3] {
        [(self.0 >> 38) as i32, (self.0 << 52 >> 52) as i32, (self.0 << 26 >> 38) as i32]
    }
}

/// `RawAnimation.Stage`.
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct SentStage {
    name: String,
    loop_type: String,
    wait: VarInt,
}

/// `RawAnimation`. `None` when one of its loop types has no name to send.
fn pack(animation: &RawAnimation) -> Option<Vec<SentStage>> {
    let stage = |s: &RawStage| Some(SentStage { name: s.name.clone(), loop_type: s.loop_type.id()?, wait: VarInt(s.wait_ticks) });
    animation.stages().iter().map(stage).collect()
}
fn unpack(sent: Vec<SentStage>) -> RawAnimation {
    let stage = |s: SentStage| RawStage { loop_type: LoopType::named(&s.loop_type), name: s.name, wait_ticks: s.wait.0, is_wait: false };
    RawAnimation::from_stages(sent.into_iter().map(stage).collect())
}

/// What a message says about the thing.
trait Who: PayloadCodec + Send + Sync + 'static {
    fn find(self, host: &dyn ClientHost) -> Option<Target>;
}
impl Who for Pos {
    fn find(self, host: &dyn ClientHost) -> Option<Target> {
        Some(Target::Block(host.client_session().client_level()?, self.place()))
    }
}
/// The number of a mob, and whether GeckoLib draws it in place of somebody else.
#[derive(Clone, Copy, Debug, PartialEq, PayloadCodec)]
struct Being(VarInt, bool);
impl Who for Being {
    fn find(self, host: &dyn ClientHost) -> Option<Target> {
        let entity = host.entity(self.0.0 as u32)?;
        Some(if self.1 { Target::Replaced(entity) } else { Target::Entity(entity) })
    }
}
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Named(String, VarLong);

/// What a message wants.
trait What: PayloadCodec + Send + Sync + 'static {
    fn order(self) -> Order;
}
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Start(Option<String>, String);
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Stop(Option<String>, Option<String>);
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Play(Vec<SentStage>);
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Still(String);
impl What for Start {
    fn order(self) -> Order {
        Order::Trigger { controller: self.0, animation: self.1 }
    }
}
impl What for Stop {
    fn order(self) -> Order {
        Order::StopTriggered { controller: self.0, animation: self.1 }
    }
}
impl What for Play {
    fn order(self) -> Order {
        Order::Play(unpack(self.0))
    }
}
impl What for Still {
    fn order(self) -> Order {
        Order::StopPlaying(self.0)
    }
}

/// One message: whom it's about, and what it wants.
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Told<A, B>(A, B);

/// The four messages about one sort of thing.
struct Way<A> {
    start: ToClient<Told<A, Start>>,
    stop: ToClient<Told<A, Stop>>,
    play: ToClient<Told<A, Play>>,
    still: ToClient<Told<A, Still>>,
}
struct Ways {
    block: Way<Pos>,
    being: Way<Being>,
    named: Way<Named>,
}
static WAYS: OnceLock<Ways> = OnceLock::new();

pub(crate) fn register(registrar: &mut dyn Registrar) {
    let to = |told: Told<Named, Order>, context: &mut dyn IPayloadContext| {
        let Told(Named(name, id), order) = told;
        let host = context.client_host().map_err(|error| format!("{error:?}"))?;
        if let Some((animatable, instance)) = singleton(&name, id.0) {
            animatable.act(&instance, act(host, &order));
        }
        Ok(())
    };
    fn here<A: Who, B: What>(Told(who, what): Told<A, B>, context: &mut dyn IPayloadContext) -> Result<(), String> {
        let host = context.client_host().map_err(|error| format!("{error:?}"))?;
        if let Some(target) = who.find(host) {
            target.act(host, &what.order());
        }
        Ok(())
    }
    let mut handlers = registrar.payload_handlers();
    let mut sends = handlers.registrar("geckolib");
    let id = |name: &str| PayloadId(format!("geckolib:{name}"));
    let ways = Ways {
        block: Way {
            start: sends.play_to_client_typed(id("blockentity_anim_trigger"), here),
            stop: sends.play_to_client_typed(id("stop_triggered_blockentity_anim"), here),
            play: sends.play_to_client_typed(id("stateless_block_entity_play_anim"), here),
            still: sends.play_to_client_typed(id("stateless_block_entity_stop_anim"), here),
        },
        being: Way {
            start: sends.play_to_client_typed(id("entity_anim_trigger"), here),
            stop: sends.play_to_client_typed(id("stop_triggered_entity_anim"), here),
            play: sends.play_to_client_typed(id("stateless_entity_play_anim"), here),
            still: sends.play_to_client_typed(id("stateless_entity_stop_anim"), here),
        },
        named: Way {
            start: sends.play_to_client_typed(id("singleton_anim_trigger"), move |Told(a, b): Told<_, Start>, c| to(Told(a, b.order()), c)),
            stop: sends.play_to_client_typed(id("stop_triggered_singleton_anim"), move |Told(a, b): Told<_, Stop>, c| to(Told(a, b.order()), c)),
            play: sends.play_to_client_typed(id("stateless_singleton_play_anim"), move |Told(a, b): Told<_, Play>, c| to(Told(a, b.order()), c)),
            still: sends.play_to_client_typed(id("stateless_singleton_stop_anim"), move |Told(a, b): Told<_, Still>, c| to(Told(a, b.order()), c)),
        },
    };
    let _ = WAYS.set(ways);
}

/// Who gets it.
enum Watchers {
    Chunk(LevelRef, [i32; 3]),
    /// Those who see it and, when it's a player, themselves.
    Entity(EntityRef),
}
impl Watchers {
    fn tell<T: PayloadCodec + 'static>(&self, host: &mut dyn ServerHost, by: &ToClient<T>, value: &T) -> Result<(), PayloadSendError> {
        match *self {
            Self::Chunk(level, [x, _, z]) => {
                let chunk = level.chunk_ref(host, [x >> 4, z >> 4]).ok_or(PayloadSendError::StaleEpoch)?;
                by.send_tracking_chunk(host, chunk, value)?;
            }
            Self::Entity(entity) => {
                by.send_tracking_entity(host, entity, value)?;
                if let Some(player) = host.living(entity).and_then(|living| living.player(host)) {
                    by.send(host, player, value)?;
                }
            }
        }
        Ok(())
    }
}

impl Ways {
    fn send(&self, host: &mut dyn ServerHost, target: &Target, order: &Order) -> Result<(), PayloadSendError> {
        match target {
            Target::Block(level, pos) => self.block.send(host, &Watchers::Chunk(*level, *pos), Pos::of(*pos), order),
            Target::Entity(entity) => self.being.send(host, &Watchers::Entity(*entity), Being(VarInt(entity.id() as i32), false), order),
            Target::Replaced(entity) => self.being.send(host, &Watchers::Entity(*entity), Being(VarInt(entity.id() as i32), true), order),
            Target::Singleton { name, id, near } => {
                self.named.send(host, &Watchers::Entity(*near), Named(name.clone(), VarLong(*id)), order)
            }
        }
    }
}
impl<A: PayloadCodec + 'static> Way<A> {
    fn send(&self, host: &mut dyn ServerHost, to: &Watchers, who: A, order: &Order) -> Result<(), PayloadSendError> {
        match order.clone() {
            Order::Trigger { controller, animation } => to.tell(host, &self.start, &Told(who, Start(controller, animation))),
            Order::StopTriggered { controller, animation } => to.tell(host, &self.stop, &Told(who, Stop(controller, animation))),
            Order::Play(animation) => {
                let Some(stages) = pack(&animation) else {
                    // In Java this ends the connection of everybody who should have got it.
                    say!("LoopType has not been registered before being used! {} isn't sent", animation.key());
                    return Ok(());
                };
                to.tell(host, &self.play, &Told(who, Play(stages)))
            }
            Order::StopPlaying(name) => to.tell(host, &self.still, &Told(who, Still(name))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{decode_payload, encode_payload};

    #[test]
    fn places_go_there_and_back() {
        for place in [[0, 0, 0], [-1, -64, -1], [30_000_000, 319, -30_000_000], [-7, -2048, 5]] {
            assert_eq!(Pos::of(place).place(), place);
        }
        // `new BlockPos(1, 2, 3).asLong()`.
        assert_eq!(Pos::of([1, 2, 3]).0, 274_877_919_234);
    }

    #[test]
    fn a_message_looks_as_in_java() {
        let told = Told(Being(VarInt(300), false), Start(None, "go".to_owned()));
        let bytes = encode_payload(&told, 100).unwrap();
        assert_eq!(bytes, [0xAC, 2, 0, 0, 2, b'g', b'o']);
        assert_eq!(decode_payload::<Told<Being, Start>>(&bytes).unwrap(), told);
    }

    /// Read from what a real Java server sent. Both names mean the same to whoever reads them.
    #[test]
    fn the_end_of_a_movement_has_the_name_that_java_sends() {
        let names = [LoopType::PlayOnce, LoopType::Loop, LoopType::HoldOnLastFrame].map(|end| end.id().unwrap());
        assert_eq!(names, ["false", "true", "hold_on_last_frame"]);
        for (end, long) in [(LoopType::PlayOnce, "play_once"), (LoopType::Loop, "loop")] {
            assert_eq!(LoopType::named(&end.id().unwrap()), end);
            assert_eq!(LoopType::named(long), end);
        }
    }

    #[test]
    fn a_row_of_animations_travels() {
        let row = RawAnimation::begin().then_loop("a").then_wait(5).then_play_and_hold("b");
        let sent = unpack(pack(&row).unwrap());
        assert_eq!(sent, row);
        // A wait that travelled is looked up as an animation, as in the original.
        assert!(!sent.stages()[1].is_wait);
        assert!(pack(&RawAnimation::begin().then_play("a")).is_none());
    }
}
