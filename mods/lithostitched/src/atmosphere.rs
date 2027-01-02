//! What a structure does to the sky, the fog, the sounds and the music for those who are in it.
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};

use mod_api::{ClientHost, HostSide, LevelRef, PayloadCodec, PayloadId, Registrar, ServerHost, ToClient};
use serde_json::Value;

use crate::json::full;
use crate::modifiers::attributes;
use crate::world::{Registry, World};

/// In how many ticks the old gives way to the new.
pub const FADE: i64 = 40;
/// The server looks again after so many ticks of levels: all levels count together.
const PAUSE: i64 = 5;
/// This attribute lets the music that plays end.
pub const RESET_MUSIC: &str = "lithostitched:reset_music";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// ------------------------------------------------------------------------------------------------------ the open world

type Region = Box<dyn Fn(&str, [i32; 3]) -> Option<String> + Send + Sync>;

/// What is asked of the world that is open in this game, by the server and by the F3 screen.
pub struct Open {
    /// Its dimensions, in the order they tick.
    pub dimensions: Vec<String>,
    /// The structures with attributes, and those attributes as JSON.
    pub structures: BTreeMap<String, String>,
    /// The line about regions, in a dimension and at a block.
    pub region: Region,
}

static OPEN: RwLock<Option<Arc<Open>>> = RwLock::new(None);

pub fn open(world: Open) {
    *OPEN.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(world));
}

pub fn closed() {
    *OPEN.write().unwrap_or_else(PoisonError::into_inner) = None;
    lock(&INSIDE).clear();
}

fn opened() -> Option<Arc<Open>> {
    OPEN.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The order in which a server ticks its dimensions.
pub fn in_order<'a>(dimensions: impl Iterator<Item = &'a String>) -> Vec<String> {
    let first = ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end"];
    let mut all: Vec<String> = dimensions.cloned().collect();
    all.sort_by_key(|id| {
        let (space, path) = id.split_once(':').unwrap_or(("minecraft", id));
        (first.iter().position(|name| name == id).unwrap_or(first.len()), path.to_owned(), space.to_owned())
    });
    all
}

/// The line on the F3 screen: only for a world that is open in this very game.
pub fn region_line(host: &dyn ClientHost) -> Option<String> {
    let open = opened()?;
    let camera = host.camera_entity()?;
    (open.region)(camera.level(host)?.dimension_id(), camera.block_position(host)?)
}

// ---------------------------------------------------------------------------------------------------------- the server

/// JSON in pieces: one text in a message can have 4,096 bytes, and a letter has at most 4.
const PIECE: usize = 1024;

fn pieces(text: &str) -> Vec<String> {
    let letters: Vec<char> = text.chars().collect();
    letters.chunks(PIECE).map(|piece| piece.iter().collect()).collect()
}

#[derive(PayloadCodec)]
struct Attributes {
    json: Vec<String>,
}

static SEND: OnceLock<ToClient<Attributes>> = OnceLock::new();

/// The timelines of single biomes: `engine::biome_times`.
#[derive(PayloadCodec)]
struct Times {
    json: Vec<String>,
}

static SEND_TIMES: OnceLock<ToClient<Times>> = OnceLock::new();
/// Those of the world that is open here.
static TIMES: RwLock<Option<Arc<Value>>> = RwLock::new(None);
/// Whether there is anything at all to ask of them, so that asking costs nothing when there isn't.
static ANY_HOURS: AtomicBool = AtomicBool::new(false);

pub fn set_times(times: Option<&Value>) {
    *TIMES.write().unwrap_or_else(PoisonError::into_inner) = times.cloned().map(Arc::new);
}

pub fn times_here() -> Option<Arc<Value>> {
    TIMES.read().unwrap_or_else(PoisonError::into_inner).clone()
}

thread_local! {
    static LOOKED_AT: Cell<[i32; 3]> = const { Cell::new([0; 3]) };
}

/// The creature that this thread picks a look for stands here.
pub fn look_at(place: [i32; 3]) {
    if any_hours() {
        LOOKED_AT.set(place);
    }
}

pub fn looked_at() -> [i32; 3] {
    LOOKED_AT.get()
}

#[inline]
pub fn any_hours() -> bool {
    ANY_HOURS.load(Ordering::Relaxed)
}

pub fn set_any_hours(any: bool) {
    ANY_HOURS.store(any, Ordering::Relaxed);
}

/// Tells a player who comes in.
pub fn welcome(host: &mut dyn ServerHost, player: u128) {
    let Some(json) = times_here().map(|times| pieces(&times.to_string())) else { return };
    let Some(send) = SEND_TIMES.get() else { return };
    let all = host.players().server_players();
    let Some(player) = all.into_iter().find(|other| other.entity().uuid(host) == Some(player)) else { return };
    if let Err(error) = send.send(host, player, &Times { json }) {
        say!("[lithostitched] A player couldn't be told about the biomes' times of day: {error:?}");
    }
}

pub fn register(registrar: &mut dyn Registrar) {
    let mut payloads = registrar.payload_handlers();
    let send = payloads.registrar("1").optional().play_to_client_typed::<Attributes>(
        PayloadId("lithostitched:apply_structure_attributes".into()),
        |value, _| {
            lock(&SKY).update(serde_json::from_str(&value.json.concat()).unwrap_or_default());
            ANY.store(true, Ordering::Relaxed);
            Ok(())
        },
    );
    let _ = SEND.set(send);
    let send = payloads.registrar("1").optional().play_to_client_typed::<Times>(
        PayloadId("lithostitched:biome_timelines".into()),
        |value, _| {
            *lock(&KNOWN_TIMES) = serde_json::from_str(&value.json.concat()).ok().map(Arc::new);
            TIMED.store(true, Ordering::Relaxed);
            Ok(())
        },
    );
    let _ = SEND_TIMES.set(send);
}

/// The ticks this server has begun.
static TICKS: AtomicI64 = AtomicI64::new(0);

pub fn server_ticks() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

/// Where a player was when it was last told, and the last tick it was looked at.
#[derive(Default)]
struct Inside {
    structure: Option<String>,
    looked: i64,
}
static INSIDE: Mutex<BTreeMap<u128, Inside>> = Mutex::new(BTreeMap::new());

/// The player left, or a new one takes its place after death: the original forgets where the old one was.
pub fn forget(player: u128) {
    lock(&INSIDE).remove(&player);
}

/// Whether the original looks at the players of level `number` of `count` in one of the ticks after `last`, up to `now`.
/// It counts down once for every level that ticks. With 5 or 10 dimensions that always stops at the same ones, so each of them
/// gets a count of its own here.
fn looks(number: i64, count: i64, last: i64, now: i64) -> bool {
    let (number, count) = if count % PAUSE == 0 { (0, 1) } else { (number, count) };
    (last.max(now - PAUSE) + 1..=now).any(|tick| ((tick - 1) * count + number + 1) % PAUSE == 0)
}

fn server_level(host: &mut dyn ServerHost, level: LevelRef) {
    let Some(open) = opened().filter(|open| !open.structures.is_empty()) else { return };
    let Some(send) = SEND.get() else { return };
    let count = open.dimensions.len() as i64;
    let Some(number) = open.dimensions.iter().position(|id| id == level.dimension_id()) else { return };
    let now = TICKS.load(Ordering::Relaxed);
    for player in level.online_players(host).unwrap_or_default() {
        let Some(id) = player.entity().uuid(host) else { continue };
        let last = lock(&INSIDE).get(&id).map_or(now - 1, |inside| inside.looked);
        if !looks(number as i64, count, last, now) {
            lock(&INSIDE).entry(id).or_default().looked = now;
            continue;
        }
        // Nothing is said about a chunk that isn't there, or that another thread has.
        let Some(at) = player.entity().block_position(host) else { continue };
        let Some(found) = level.structures_at(host, at) else { continue };
        let found = found.into_iter().find(|structure| structure.in_piece).map(|found| found.structure);
        let json = {
            let mut all = lock(&INSIDE);
            let inside = all.entry(id).or_default();
            inside.looked = now;
            if inside.structure == found {
                continue;
            }
            // A structure without attributes changes nothing: those of the last one stay.
            let json = match &found {
                Some(name) => open.structures.get(name).cloned(),
                None => Some("{}".to_owned()),
            };
            let Some(json) = json else { continue };
            inside.structure = found;
            json
        };
        if let Err(error) = send.send(host, player, &Attributes { json: pieces(&json) }) {
            say!("[lithostitched] A player couldn't be told about the structure they are in: {error:?}");
        }
    }
}

// ---------------------------------------------------------------------------------------------------------- the client

/// The attributes of the structure this player is in, and of the one before it.
#[derive(Clone)]
pub struct Sky {
    /// Another number for every change.
    pub number: u64,
    pub previous: Arc<Value>,
    pub current: Arc<Value>,
    /// How long ago that changed. After a change halfway the next one it starts halfway too.
    pub ticks: i64,
}

static SKY: std::sync::LazyLock<Mutex<Sky>> = std::sync::LazyLock::new(|| Mutex::new(Sky::new()));

impl Sky {
    fn new() -> Self {
        static NUMBER: AtomicU64 = AtomicU64::new(1);
        let nothing = Arc::new(Value::Null);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        Self { number, previous: nothing.clone(), current: nothing, ticks: 0 }
    }

    fn update(&mut self, new: Value) {
        let previous = self.current.clone();
        *self = Self { previous, current: Arc::new(new), ticks: (FADE - self.ticks).max(0), ..Self::new() };
    }

    /// How far the new attributes have come in, from 0 to 1.
    pub fn come(&self) -> f32 {
        self.ticks.min(FADE) as f32 / FADE as f32
    }

    /// Whether the old ones still count.
    pub fn fading(&self) -> bool {
        f64::from(self.come()) < 0.999
    }

    fn does_something(&self) -> bool {
        let any = |map: &Value| map.as_object().is_some_and(|map| !map.is_empty());
        any(&self.current) || (self.ticks <= FADE && any(&self.previous))
    }

    /// Whether the music that plays has to end.
    pub fn stops_music(&self) -> bool {
        self.ticks <= FADE && [&self.previous, &self.current].iter().any(|map| map.get(RESET_MUSIC).is_some())
    }
}

/// Whether there may be anything to show, so that asking costs nothing when there isn't.
static ANY: AtomicBool = AtomicBool::new(false);

/// What this player's client should show now. `None` nearly always.
pub fn sky() -> Option<Sky> {
    if !ANY.load(Ordering::Relaxed) {
        return None;
    }
    let sky = lock(&SKY);
    sky.does_something().then(|| sky.clone())
}

static KNOWN_TIMES: Mutex<Option<Arc<Value>>> = Mutex::new(None);
static TIMED: AtomicBool = AtomicBool::new(false);

/// What this player's client knows about the timelines of single biomes. `None` nearly always.
pub fn times() -> Option<Arc<Value>> {
    if !TIMED.load(Ordering::Relaxed) {
        return None;
    }
    lock(&KNOWN_TIMES).clone()
}

/// The client left a world.
pub fn left() {
    TIMED.store(false, Ordering::Relaxed);
    *lock(&KNOWN_TIMES) = None;
}

/// A new level on the client starts without any.
pub fn new_level() {
    *lock(&SKY) = Sky::new();
    ANY.store(false, Ordering::Relaxed);
}

fn tick_sky() {
    let mut sky = lock(&SKY);
    sky.ticks += 1;
    ANY.store(sky.does_something(), Ordering::Relaxed);
}

pub fn level_tick(host: HostSide<'_>, level: LevelRef) {
    match host {
        HostSide::Server(host) => server_level(host, level),
        HostSide::Client(_) => tick_sky(),
    }
}

/// The attributes of all structures that have any.
pub fn of_structures(world: &World) -> BTreeMap<String, String> {
    let any = |value: &&Value| value.as_object().is_some_and(|map| !map.is_empty());
    let texts = world.registries.get("structures").map(Registry::texts).unwrap_or_default();
    let found = texts.into_iter().filter_map(|(id, text)| {
        if !text.contains("\"attributes\"") {
            return None;
        }
        let structure: Value = serde_json::from_str(&text).ok()?;
        // Only this mod's own kind of structure has them.
        let kind = structure["type"].as_str().map(full);
        (kind.as_deref() == Some("lithostitched:delegating")).then_some(())?;
        let all = Value::Object(attributes(structure.get("attributes").filter(any)?).ok()?);
        Some((id, all.to_string()))
    });
    found.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_dimension_has_its_turn() {
        let turns = |count: i64, number: i64| (1..=50).filter(|now| looks(number, count, now - 1, *now)).count();
        for count in 1..=16 {
            assert!((0..count).all(|number| turns(count, number) == 10), "{count} dimensions");
        }
        // With four each has its own tick, as in the original.
        assert_eq!((0..4).map(|number| (1..=5).find(|now| looks(number, 4, now - 1, *now))).collect::<Vec<_>>(), [2, 3, 4, 5].map(Some));
        // One dimension: the fifth tick. A thread that missed some ticks still looks once.
        assert!(looks(0, 1, 4, 5) && !looks(0, 1, 5, 9) && looks(0, 1, 5, 12));
    }

    #[test]
    fn dimensions_are_in_the_servers_order() {
        let all = ["a:z", "b:a", "minecraft:the_end", "minecraft:overworld", "a:a", "minecraft:the_nether"].map(str::to_owned);
        let order = ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end", "a:a", "b:a", "a:z"];
        assert_eq!(in_order(all.iter()), order);
    }

    #[test]
    fn a_sky_comes_and_goes() {
        let mut sky = Sky::new();
        assert!(!sky.does_something());
        sky.ticks = 100;
        sky.update(json!({"minecraft:visual/fog_color": "#ff0000"}));
        assert_eq!((sky.ticks, sky.come(), sky.fading()), (0, 0.0, true));
        sky.ticks = 10;
        // Out again after a quarter: what came in for a quarter has a quarter to go.
        sky.update(json!({}));
        assert_eq!((sky.ticks, sky.come()), (30, 0.75));
        assert!(sky.does_something() && !sky.stops_music());
        sky.ticks = 41;
        assert!(!sky.does_something() && !sky.fading());
        sky.update(json!({RESET_MUSIC: true}));
        assert!(sky.stops_music());
        sky.ticks = 41;
        assert!(sky.does_something() && !sky.stops_music());
    }

    #[test]
    fn a_long_text_goes_in_pieces() {
        let text = "\u{1F30B}".repeat(PIECE * 2 + 1);
        let pieces = pieces(&text);
        assert_eq!((pieces.len(), pieces[0].len(), pieces.concat()), (3, 4096, text));
    }

    #[test]
    fn only_our_kind_of_structure_has_attributes() {
        let mut world = World::default();
        let ours = json!({"type": "delegating", "delegate": "a:b", "attributes": {"visual/fog_color": "#ffffff"}});
        for (id, value) in [
            ("a:no", ours),
            ("a:yes", json!({"type": "lithostitched:delegating", "delegate": "a:b", "attributes": {"visual/fog_color": "#ffffff"}})),
            ("a:none", json!({"type": "lithostitched:delegating", "delegate": "a:b", "attributes": {}})),
            ("a:village", json!({"type": "minecraft:jigsaw", "attributes": {"visual/fog_color": "#ffffff"}})),
        ] {
            world.registry("structures").set(id, value);
        }
        let found = of_structures(&world);
        assert_eq!(found.into_iter().collect::<Vec<_>>(), [("a:yes".to_owned(), r##"{"minecraft:visual/fog_color":"#ffffff"}"##.to_owned())]);
    }
}
