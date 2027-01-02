// What the timelines of single biomes say at this moment, and everything that follows it: rules of the game, creatures,
// music and sounds. In Java that's the last layer of every answer the game asks for at a place: `fnr_litho_hours`.
use ::horizon_client::biome::{Biomes, parse_costs, parse_entries};
use ::horizon_client::mobs::{Mob, MobWorld, PlayerView};
use ::horizon_client::world::World;
use ::horizon_core::LevelKey;
use ::horizon_core::position::BlockPos;
use ::horizon_core::random::RandomSource;
use ::horizon_world::dimension_type::{BedRule, BedRuleTest, DimensionFacts, MOON_BRIGHTNESS_PER_PHASE};
use ::horizon_world::environment_attributes::{Attribute, AttributeMap, Dynamic, Entry, Kind, Value, attribute};
use ::horizon_world::environment_timeline::{Timeline, TrackSampler};
use ::horizon_world::level::classes::Class;
use ::horizon_world::registry::BlockStateId;
use ::mod_lithostitched::atmosphere;
use ::serde_json::Value as Json;
use ::std::cell::{Cell, RefCell};
use ::std::collections::HashMap;
use ::std::sync::{Arc, Mutex, RwLock};

use super::fnr_litho_engine::lock;
use crate::game::{Game, GameLevel, LevelDimension, Ticks};

type At = [i32; 3];

// ------------------------------------------------------------------------------------------------------ the timelines

struct Track {
    attribute: &'static Attribute,
    clock: String,
    /// `append` or `overlay`: the game knows these for a biome, not for a timeline.
    more: Option<String>,
    sampler: TrackSampler,
}

/// The timelines of single biomes, read.
pub struct Times {
    biomes: HashMap<String, Vec<Track>>,
    clocks: Vec<String>,
}

pub type Said = HashMap<String, Arc<AttributeMap>>;

impl Times {
    /// `everything`: also what a server keeps for itself.
    pub fn read(json: &::mod_lithostitched::serde_json::Value, everything: bool) -> Option<Self> {
        let json: Json = ::serde_json::from_str(&json.to_string()).ok()?;
        let (mut biomes, mut clocks) = (HashMap::new(), Vec::new());
        for (biome, names) in json["biomes"].as_object()? {
            let mut tracks = Vec::new();
            for name in names.as_array().into_iter().flatten().filter_map(Json::as_str) {
                match timeline(&json["timelines"][name]) {
                    Ok(new) => tracks.extend(new.into_iter().filter(|track| everything || track.attribute.synced())),
                    Err(error) => ::log::error!("Lithostitched: the timeline {name}: {error}"),
                }
            }
            for track in &tracks {
                if !clocks.contains(&track.clock) {
                    clocks.push(track.clock.clone());
                }
            }
            biomes.insert(biome.clone(), tracks);
        }
        Some(Self { biomes, clocks })
    }

    pub fn hands(&self, clock: &dyn Fn(&str) -> i64) -> Vec<i64> {
        self.clocks.iter().map(|name| clock(name)).collect()
    }

    /// What they say now, for each biome that has any.
    pub fn say(&self, hands: &[i64]) -> Said {
        let clock = |name: &str| self.clocks.iter().position(|clock| clock == name).map_or(0, |place| hands[place]);
        let read = |tracks: &Vec<Track>| {
            let mut entries: Vec<(&'static Attribute, Vec<Entry>)> = Vec::new();
            for track in tracks {
                let entry = more(track.more.as_deref(), track.sampler.sample(clock(&track.clock)));
                match entries.iter_mut().find(|(other, _)| other.id == track.attribute.id) {
                    Some((_, list)) => list.push(entry),
                    None => entries.push((track.attribute, vec![entry])),
                }
            }
            AttributeMap::from_entries(entries.into_iter().map(|(attribute, mut list)| {
                if list.len() == 1 {
                    return (attribute, list.remove(0));
                }
                let all = move |value: &Value| Some(Entry::Override(list.iter().fold(value.clone(), |value, entry| entry.apply(&value))));
                (attribute, Entry::Dynamic(Dynamic(Arc::new(all))))
            }))
        };
        self.biomes.iter().map(|(biome, tracks)| (biome.clone(), Arc::new(read(tracks)))).collect()
    }
}

fn timeline(json: &Json) -> Result<Vec<Track>, String> {
    let mut json = json.clone();
    let mut kinds = HashMap::new();
    for (id, track) in json["tracks"].as_object_mut().into_iter().flatten() {
        let Some(attribute) = attribute(id).filter(|attribute| attribute.kind == Kind::Other) else { continue };
        let allowed = match attribute.id {
            "visual/ambient_particles" => "append",
            "gameplay/natural_mob_spawns" => "overlay",
            _ => continue,
        };
        if track["modifier"] == allowed {
            track.as_object_mut().and_then(|track| track.remove("modifier"));
            kinds.insert(attribute.id, allowed.to_owned());
        }
    }
    let time = Timeline::parse(&json)?;
    let of = |track: &::horizon_world::environment_timeline::Track| Track {
        attribute: track.attribute,
        clock: time.clock.clone(),
        more: kinds.get(track.attribute.id).cloned(),
        sampler: track.sampler(time.period),
    };
    Ok(time.tracks.iter().map(of).collect())
}

/// `ListModifier.append` and `MobSpawnSettingsModifier.overlay`.
fn more(kind: Option<&str>, entry: Entry) -> Entry {
    let (Some(kind), Entry::Override(Value::Other(more))) = (kind, &entry) else { return entry };
    let (more, append) = (more.clone(), kind == "append");
    Entry::Dynamic(Dynamic(Arc::new(move |below: &Value| {
        let Value::Other(below) = below else { return None };
        Some(Entry::Override(Value::Other(if append { appended(below, &more) } else { overlaid(below, &more) })))
    })))
}

fn appended(below: &Json, more: &Json) -> Json {
    let list = |json: &Json| json.as_array().cloned().unwrap_or_else(|| if json.is_null() { Vec::new() } else { vec![json.clone()] });
    let mut all = list(below);
    all.extend(list(more));
    Json::Array(all)
}

/// Each kind of creature, and each cost, that the second one names comes from there.
fn overlaid(below: &Json, more: &Json) -> Json {
    let part = |name: &str| {
        let mut all = below[name].as_object().cloned().unwrap_or_default();
        all.extend(more[name].as_object().cloned().unwrap_or_default());
        Json::Object(all)
    };
    ::serde_json::json!({ "spawns_by_category": part("spawns_by_category"), "spawn_costs": part("spawn_costs") })
}

// ----------------------------------------------------------------------------------------------------------- right now

struct Clockwork {
    from: Arc<::mod_lithostitched::serde_json::Value>,
    times: Arc<Times>,
    hands: Vec<i64>,
    said: Arc<Said>,
}

impl Clockwork {
    /// The same again, unless a clock moved or the timelines changed.
    fn tick(
        old: Option<&Self>,
        from: Arc<::mod_lithostitched::serde_json::Value>,
        everything: bool,
        clock: &dyn Fn(&str) -> i64,
    ) -> Option<Self> {
        let same = old.filter(|old| Arc::ptr_eq(&old.from, &from));
        let times = match same {
            Some(old) => old.times.clone(),
            None => Arc::new(Times::read(&from, everything)?),
        };
        let hands = times.hands(clock);
        let said = match same.filter(|old| old.hands == hands) {
            Some(old) => old.said.clone(),
            None => Arc::new(times.say(&hands)),
        };
        Some(Self { from, times, hands, said })
    }
}

static SERVER: RwLock<Option<Clockwork>> = RwLock::new(None);

::std::thread_local! {
    static PLAYER: RefCell<Option<Clockwork>> = const { RefCell::new(None) };
    /// What counts for the creature this thread is busy with, or for the place that it asks about.
    static HERE: RefCell<Option<Arc<AttributeMap>>> = const { RefCell::new(None) };
    /// What counted before each `enter` that is still going on.
    static BEFORE: RefCell<Vec<Option<Arc<AttributeMap>>>> = const { RefCell::new(Vec::new()) };
    /// The same for `begin`.
    static ASKED: Cell<bool> = const { Cell::new(false) };
    static USING: Cell<bool> = const { Cell::new(false) };
    static BEGUN: RefCell<Vec<Option<Pretends>>> = const { RefCell::new(Vec::new()) };
}

/// The clocks of a server went on.
pub fn clocks(game: &Game<'_>) {
    let times = atmosphere::times_here();
    if times.is_none() && !atmosphere::any_hours() || !game.is_logical_server() {
        return;
    }
    let mut server = SERVER.write().unwrap_or_else(::std::sync::PoisonError::into_inner);
    let new = times.and_then(|times| Clockwork::tick(server.as_ref(), times, true, &|name| game.named_clock_time(name)));
    *server = new;
    atmosphere::set_any_hours(server.is_some() || atmosphere::times().is_some());
}

/// The same for the player's game, before every frame.
pub fn frame(game: &Game<'_>, clock: &dyn Fn(&str) -> i64) -> Option<Arc<Said>> {
    let times = atmosphere::times().filter(|_| !game.is_logical_server());
    PLAYER.with_borrow_mut(|player| {
        *player = times.and_then(|times| Clockwork::tick(player.as_ref(), times, false, clock));
        let player = player.as_ref()?;
        atmosphere::set_any_hours(true);
        Some(player.said.clone())
    })
}

fn said() -> Option<Arc<Said>> {
    if !atmosphere::any_hours() {
        return None;
    }
    if super::fnr_litho_sky::is_client() {
        return PLAYER.with_borrow(|player| player.as_ref().map(|player| player.said.clone()));
    }
    let server = SERVER.read().unwrap_or_else(::std::sync::PoisonError::into_inner);
    server.as_ref().map(|server| server.said.clone())
}

/// What this biome's timelines say now. `None` nearly always.
pub fn of_biome(biome: &str) -> Option<Arc<AttributeMap>> {
    said()?.get(biome).cloned()
}

pub fn of_place(world: &World, biomes: &Biomes, [x, y, z]: At) -> Option<Arc<AttributeMap>> {
    let said = said()?;
    let chunk = world.chunks.get(&(x >> 4, z >> 4))?;
    said.get(&biomes.get(chunk.biome(x, y, z)).name).cloned()
}

fn in_game(game: &Game<'_>, at: At) -> Option<Arc<AttributeMap>> {
    if !atmosphere::any_hours() {
        return None;
    }
    of_place(&game.world, super::fnr_litho_sky::biomes(game), at)
}

fn in_level(level: &GameLevel<'_>, at: BlockPos) -> Option<Arc<AttributeMap>> {
    of_place(level.world, level.biomes, [at.x, at.y, at.z])
}

/// The value over the one that's there. `None` when nothing is said about it.
fn over(map: &AttributeMap, id: &str, below: Value) -> Option<Value> {
    let attribute = attribute(id)?;
    map.get(attribute)?;
    Some(attribute.sanitize(map.apply(attribute, &below)))
}

pub fn flag(map: &AttributeMap, id: &str, below: bool) -> bool {
    match over(map, id, Value::Bool(below)) {
        Some(Value::Bool(new)) => new,
        _ => below,
    }
}

fn number(map: &AttributeMap, id: &str, below: f32) -> f32 {
    match over(map, id, Value::Float(below)) {
        Some(Value::Float(new)) => new,
        _ => below,
    }
}

fn thing(map: &AttributeMap, id: &str) -> Option<Json> {
    match over(map, id, Value::Other(Json::Null)) {
        Some(Value::Other(new)) => Some(new),
        _ => None,
    }
}

// ------------------------------------------------------------------------------------------------- one place at a time

/// As long as this lives, `HERE` counts for this thread.
pub struct Busy(Option<Arc<AttributeMap>>);

impl Drop for Busy {
    fn drop(&mut self) {
        HERE.set(self.0.take());
    }
}

fn busy(map: Option<Arc<AttributeMap>>) -> Busy {
    Busy(HERE.replace(map))
}

/// Everything until `leave` is about this place.
pub fn enter(game: &Game<'_>, at: At) {
    if atmosphere::any_hours() {
        let before = HERE.replace(in_game(game, at));
        BEFORE.with_borrow_mut(|all| all.push(before));
    }
}

/// Some questions of the game can't be changed at their end. So they are asked again from their beginning: true the first
/// time, false when they come back.
pub fn first() -> bool {
    atmosphere::any_hours() && !ASKED.replace(!ASKED.get())
}

pub fn leave() {
    if atmosphere::any_hours()
        && let Some(before) = BEFORE.with_borrow_mut(Vec::pop)
    {
        HERE.set(before);
    }
}

fn here() -> Option<Arc<AttributeMap>> {
    if !atmosphere::any_hours() {
        return None;
    }
    HERE.with_borrow(Clone::clone)
}

fn bed_rule(map: &AttributeMap, id: &str, below: &BedRule) -> Option<BedRule> {
    let json = thing(map, id)?;
    let test = |name: &str| match json[name].as_str() {
        Some("always") => BedRuleTest::Always,
        Some("when_dark") => BedRuleTest::WhenDark,
        _ => BedRuleTest::Never,
    };
    let new = BedRule {
        can_sleep: test("can_sleep"),
        can_set_spawn: test("can_set_spawn"),
        destroy_on_use: json["destroy_on_use"] == true,
        destroy_on_leave: json["destroy_on_leave"] == true,
        error_message: json.get("error_message").filter(|message| !message.is_null()).cloned(),
    };
    (new != *below).then_some(new)
}

/// The rules of a dimension that these timelines change. `None` when they change nothing.
fn changed(facts: &DimensionFacts, map: &AttributeMap) -> Option<DimensionFacts> {
    let rules = |facts: &DimensionFacts| {
        [
            ("gameplay/water_evaporates", facts.water_evaporates),
            ("gameplay/respawn_anchor_works", facts.respawn_anchor_works),
            ("gameplay/nether_portal_spawns_piglin", facts.nether_portal_spawns_piglin),
            ("gameplay/piglins_zombify", facts.piglins_zombify),
            ("gameplay/snow_golem_melts", facts.snow_golem_melts),
            ("gameplay/can_start_raid", facts.can_start_raid),
        ]
    };
    let own = rules(facts);
    let new = own.map(|(id, below)| flag(map, id, below));
    let bed = bed_rule(map, "gameplay/bed_rule", &facts.bed_rule);
    let straw = bed_rule(map, "gameplay/straw_bed_rule", &facts.straw_bed_rule);
    if own.map(|(_, below)| below) == new && bed.is_none() && straw.is_none() {
        return None;
    }
    let mut made = facts.clone();
    [
        made.water_evaporates,
        made.respawn_anchor_works,
        made.nether_portal_spawns_piglin,
        made.piglins_zombify,
        made.snow_golem_melts,
        made.can_start_raid,
    ] = new;
    made.bed_rule = bed.unwrap_or(made.bed_rule);
    made.straw_bed_rule = straw.unwrap_or(made.straw_bed_rule);
    Some(made)
}

/// The same, for whoever needs it forever. There are a few per timeline.
fn kept(facts: &DimensionFacts, map: &AttributeMap, dawn: bool) -> Option<&'static DimensionFacts> {
    let mut new = match changed(facts, map) {
        Some(new) => new,
        None if dawn => facts.clone(),
        None => return None,
    };
    if dawn {
        with_day(&mut new);
    }
    Some(forever(facts, new))
}

fn with_day(facts: &mut DimensionFacts) {
    if !facts.has_timeline("minecraft:day") {
        facts.timelines.push("minecraft:day".to_owned());
    }
}

fn forever(own: &DimensionFacts, new: DimensionFacts) -> &'static DimensionFacts {
    static MADE: Mutex<Vec<(usize, &'static DimensionFacts)>> = Mutex::new(Vec::new());
    let same = |old: &DimensionFacts| {
        let flags = |facts: &DimensionFacts| {
            [
                facts.water_evaporates,
                facts.respawn_anchor_works,
                facts.nether_portal_spawns_piglin,
                facts.piglins_zombify,
                facts.snow_golem_melts,
                facts.can_start_raid,
            ]
        };
        flags(old) == flags(&new)
            && old.id == new.id
            && old.timelines == new.timelines
            && old.bed_rule == new.bed_rule
            && old.straw_bed_rule == new.straw_bed_rule
            && (old.cloud_height, old.cloud_color_alpha) == (new.cloud_height, new.cloud_color_alpha)
    };
    let place = ::std::ptr::from_ref(own) as usize;
    let mut made = lock(&MADE);
    if let Some((_, old)) = made.iter().find(|(other, old)| *other == place && same(old)) {
        return old;
    }
    let new: &'static DimensionFacts = Box::leak(Box::new(new));
    made.push((place, new));
    new
}

/// The dimension as it is at the place this thread is busy with.
pub fn dimension(facts: &DimensionFacts) -> &DimensionFacts {
    match here() {
        Some(map) => kept(facts, &map, false).unwrap_or(facts),
        None => facts,
    }
}

pub fn static_dimension(facts: &'static DimensionFacts) -> &'static DimensionFacts {
    here().and_then(|map| kept(facts, &map, false)).unwrap_or(facts)
}

// ----------------------------------------------------------------------------------------------------------- creatures

/// The same biomes, but none so warm that a golem melts there. There is one for each world that needs it.
fn cool(biomes: &Biomes) -> &'static Biomes {
    static MADE: Mutex<Vec<(usize, usize, &'static Biomes)>> = Mutex::new(Vec::new());
    let mut made = lock(&MADE);
    let (place, list) = (::std::ptr::from_ref(biomes) as usize, biomes.list.as_ptr() as usize);
    if let Some((.., new)) = made.iter().find(|(other, inside, _)| (*other, *inside) == (place, list)) {
        return new;
    }
    let mut new = Biomes::clone(biomes);
    new.list.iter_mut().for_each(|biome| biome.temperature = biome.temperature.min(1.0));
    let new: &'static Biomes = Box::leak(Box::new(new));
    made.push((place, list, new));
    new
}

/// Whether any creature stands in a biome that says something now.
pub fn other_rules(game: &Game<'_>) -> bool {
    let at = |mob: &Mob| [mob.position.x, mob.position.y, mob.position.z].map(|part| part.floor() as i32);
    game.mobs.iter().any(|mob| in_game(game, at(mob)).is_some())
}

/// What counts for a creature in its own tick, where it stands. Some rules the game works out of the time of day itself. For
/// those the creatures that follow them get another time.
pub fn rules(m: &mut Mob, w: &mut MobWorld<'_>) {
    use ::horizon_client::mobs::Species;
    use ::horizon_client::mobs::villager::Activity;
    const NOON: i64 = 6000;
    const MIDNIGHT: i64 = 18000;
    let at = [m.position.x, m.position.y, m.position.z].map(|part| part.floor() as i32);
    let Some(map) = of_place(w.world, w.biomes, at) else { return };
    let own = w.dimension_type;
    let mut facts = changed(own, &map);
    let (day, mut hour, mut raining, mut cool) = (w.day_time.div_euclid(24000), None, w.raining, false);
    match m.species() {
        Species::HappyGhast => {
            let (height, alpha) = clouds(own, &map);
            if (height, alpha) != (own.cloud_height, own.cloud_color_alpha) {
                let facts = facts.get_or_insert_with(|| own.clone());
                // Those are kept, so not every little step of a cloud that rises.
                facts.cloud_height = (height * 16.0).round() / 16.0;
                facts.cloud_color_alpha = (alpha * 255.0).ceil() / 255.0;
            }
        }
        Species::Bee => {
            let night = own.has_timeline("minecraft:day") && (12542..23460).contains(&w.day_time.rem_euclid(24000));
            let stays = night || w.raining;
            let new = flag(&map, "gameplay/bees_stay_in_hive", stays);
            if new != stays {
                (hour, raining) = (Some(if new { MIDNIGHT } else { NOON }), raining && new);
            }
        }
        Species::Cat => hour = morning_gift(m, w, &map).map(|gift| if gift { 0 } else { NOON }),
        Species::Villager => {
            let id = if m.is_baby() { "gameplay/baby_villager_activity" } else { "gameplay/villager_activity" };
            hour = thing(&map, id).map(|name| {
                let wanted = match name.as_str().map(|name| name.trim_start_matches("minecraft:")) {
                    Some("work") => Activity::Work,
                    Some("play") => Activity::Play,
                    Some("meet") => Activity::Meet,
                    Some("rest") => Activity::Rest,
                    _ => Activity::Idle,
                };
                let of = |hour: &i64| ::horizon_client::mobs::villager::activity_at(m.is_baby(), *hour) == wanted;
                // Some have no hour of their own at this age.
                (0..24000).step_by(500).map(|hour| hour + 20).find(of).unwrap_or(20)
            });
        }
        Species::SnowGolem => cool = w.temperature(at[0], at[1], at[2]) > 1.0 && !flag(&map, "gameplay/snow_golem_melts", true),
        _ => {}
    }
    if hour.is_some() && matches!(m.species(), Species::Bee | Species::Cat) && !own.has_timeline("minecraft:day") {
        with_day(facts.get_or_insert_with(|| own.clone()));
    }
    w.monsters_burn = flag(&map, "gameplay/monsters_burn", w.monsters_burn);
    w.day_time = hour.map_or(w.day_time, |hour| day * 24000 + hour);
    w.raining = raining;
    if let Some(facts) = facts {
        w.dimension_type = forever(own, facts);
    }
    if cool {
        w.biomes = self::cool(w.biomes);
    }
}

/// Whether a cat that wakes up with its owner brings something. The game knows two chances for that: 0 and 7 in 10. So the
/// dice are thrown here, and the cat's own only come after it when it has to bring something.
fn morning_gift(m: &mut Mob, w: &MobWorld<'_>, map: &AttributeMap) -> Option<bool> {
    const ID: &str = "gameplay/cat_waking_up_gift_chance";
    map.get(attribute(ID)?)?;
    let woken = w.player.as_ref().is_some_and(|player| player.sleep_timer >= 100 && !player.sleeping);
    if !m.extra.flag || !woken {
        return Some(false);
    }
    let day = own_hour(w);
    let chance = number(map, ID, if day.is_some_and(|hour| !(362..23667).contains(&hour)) { 0.7 } else { 0.0 });
    let mut dice = m.random.clone();
    if dice.next_float() >= chance {
        return Some(false);
    }
    for _ in 0..10_000 {
        let mut ahead = m.random.clone();
        if (0..12).all(|_| ahead.next_float() < 0.7) {
            break;
        }
        m.random.next_float();
    }
    Some(true)
}

fn own_hour(w: &MobWorld<'_>) -> Option<i64> {
    w.dimension_type.has_timeline("minecraft:day").then(|| w.day_time.rem_euclid(24000))
}

fn clouds(facts: &DimensionFacts, map: &AttributeMap) -> (f32, f32) {
    let height = number(map, "visual/cloud_height", facts.cloud_height);
    let alpha = match over(map, "visual/cloud_color", Value::Argb([1.0, 1.0, 1.0, facts.cloud_color_alpha])) {
        Some(Value::Argb([.., alpha])) => alpha,
        _ => facts.cloud_color_alpha,
    };
    (height, alpha)
}

pub fn bees_stay_at(game: &Game<'_>, at: At, below: bool) -> bool {
    in_game(game, at).map_or(below, |map| flag(&map, "gameplay/bees_stay_in_hive", below))
}

/// A slime wants to come up here. The game knows five chances for that. On the heights where it asks for them nothing else
/// lets a slime come, so there the dice are thrown again.
pub fn slimes(game: &Game<'_>, reason: ::mod_api::SpawnReason, [x, y, z]: At, own: bool) -> bool {
    use ::horizon_client::mobs::{Species, spawn_rules};
    use ::mod_api::SpawnReason;
    const ID: &str = "gameplay/surface_slime_spawn_chance";
    if y <= 50 || y >= 70 || matches!(reason, SpawnReason::Spawner | SpawnReason::TrialSpawner) {
        return own;
    }
    let tag = game.res.mob_data().biome_tags.get("minecraft:allows_surface_slime_spawns");
    let zoomed = game.zoomed_biome_id([x, y, z]).map(|biome| &super::fnr_litho_sky::biomes(game).get(biome).name);
    if !tag.zip(zoomed).is_some_and(|(tag, name)| tag.contains(name)) {
        return own;
    }
    let Some(map) = in_game(game, [x, y, z]) else { return own };
    if attribute(ID).is_none_or(|attribute| map.get(attribute).is_none()) {
        return own;
    }
    ::std::thread_local! {
        static DICE: RefCell<::horizon_core::random::LegacyRandom> =
            RefCell::new(::horizon_core::random::LegacyRandom::new(0x51_1e5));
    }
    let facts = game.dimension_type();
    let light = i32::from(game.world.light(x, y, z));
    let sky = if facts.height.has_skylight { (light >> 4) - i32::from(game.sky_darken()) } else { 0 };
    let below = if facts.has_timeline("minecraft:moon") { 0.5 * facts.moon_brightness(game.world.day_time) } else { 0.0 };
    DICE.with_borrow_mut(|dice| {
        dice.next_float() < number(&map, ID, below)
            && (light & 15).max(sky) <= dice.next_int_bound(8).unwrap_or(0)
            && spawn_rules::is_valid_spawn_on(Species::Slime, game.res.facts(), game.res.mob_data(), game.world.block(x, y - 1, z))
    })
}

pub const PHASES: [&str; 8] = [
    "full_moon", "waning_gibbous", "third_quarter", "waning_crescent", "new_moon", "waxing_crescent", "first_quarter",
    "waxing_gibbous",
];

fn phase(map: &AttributeMap) -> Option<usize> {
    let phase = thing(map, "visual/moon_phase")?;
    Some(PHASES.iter().position(|name| phase == *name).unwrap_or(0))
}

pub fn moon(game: &Game<'_>, at: At, below: usize) -> usize {
    in_game(game, at).and_then(|map| phase(&map)).unwrap_or(below)
}

pub fn moon_light(game: &Game<'_>, world: &World, at: [f64; 3], below: Option<f32>) -> Option<f32> {
    if !atmosphere::any_hours() {
        return below;
    }
    let map = of_place(world, super::fnr_litho_sky::biomes(game), at.map(|part| part.floor() as i32));
    let Some(phase) = map.and_then(|map| phase(&map)) else { return below };
    below.map(|_| MOON_BRIGHTNESS_PER_PHASE[phase])
}

// -------------------------------------------------------------------------------------------------- rules at one place

/// A rule that's asked by its name.
pub fn rule(game: &Game<'_>, id: &str, at: At, below: bool) -> bool {
    in_game(game, at).map_or(below, |map| flag(&map, id, below))
}

pub fn level_creaking(level: &GameLevel<'_>, at: BlockPos, below: Option<bool>) -> Option<bool> {
    let Some(map) = in_level(level, at) else { return below };
    let id = "gameplay/creaking_active";
    if attribute(id).is_none_or(|attribute| map.get(attribute).is_none()) {
        return below;
    }
    Some(flag(&map, id, below.unwrap_or(false)))
}

pub fn level_flowers(level: &GameLevel<'_>, at: BlockPos, below: Option<bool>) -> Option<bool> {
    use ::horizon_world::environment_attributes::TriState;
    let Some(map) = in_level(level, at) else { return below };
    let state = match below {
        Some(true) => TriState::True,
        Some(false) => TriState::False,
        None => TriState::Default,
    };
    match over(&map, "gameplay/eyeblossom_open", Value::TriState(state)) {
        Some(Value::TriState(TriState::True)) => Some(true),
        Some(Value::TriState(TriState::False)) => Some(false),
        Some(Value::TriState(TriState::Default)) => None,
        _ => below,
    }
}

pub fn level_sun(level: &GameLevel<'_>, at: BlockPos, below: f32) -> f32 {
    in_level(level, at).map_or(below, |map| number(&map, "visual/sun_angle", below))
}

// ------------------------------------------------------------------------------------------------- blocks that ask it

#[derive(Clone, Copy)]
struct Pretence {
    level: LevelDimension,
    day_time: Option<i64>,
}

::std::thread_local! {
    /// The game asks its rules for these blocks of the whole level. So while such a block ticks, its level is another one:
    /// the same with the rules of this place.
    static PRETENCE: Cell<Option<Pretence>> = const { Cell::new(None) };
}

struct Pretends(Option<Pretence>);

impl Drop for Pretends {
    fn drop(&mut self) {
        PRETENCE.set(self.0);
    }
}

fn pretend(facts: &'static DimensionFacts, day_time: Option<i64>) -> Option<Pretends> {
    static KEYS: Mutex<Vec<(usize, LevelKey)>> = Mutex::new(Vec::new());
    let place = ::std::ptr::from_ref(facts) as usize;
    let mut keys = lock(&KEYS);
    let known = keys.iter().find(|(other, _)| *other == place).map(|(_, key)| *key);
    let key = match known {
        Some(key) => key,
        None => {
            let key = LevelKey::parse(&format!("lithostitched:internal/{}", keys.len())).ok()?;
            keys.push((place, key));
            key
        }
    };
    // Every world starts with an empty list of these.
    if !::std::ptr::eq(DimensionFacts::of_level(key), facts) {
        DimensionFacts::add_level(key, facts);
    }
    drop(keys);
    Some(Pretends(PRETENCE.replace(Some(Pretence { level: LevelDimension::of_level(key), day_time }))))
}

pub fn level(own: LevelDimension) -> LevelDimension {
    PRETENCE.get().map_or(own, |pretence| pretence.level)
}

pub fn day_time(own: i64) -> i64 {
    PRETENCE.get().and_then(|pretence| pretence.day_time).unwrap_or(own)
}

pub fn pretends() -> bool {
    PRETENCE.get().is_some()
}

/// The rules of a level at this place, when they differ from those of the whole level.
fn level_facts(level: &GameLevel<'_>, at: BlockPos) -> Option<&'static DimensionFacts> {
    let map = in_level(level, at)?;
    kept(DimensionFacts::of_level(level.dimension.key()), &map, false)
}

/// Until `end`, the blocks that the game changes follow the rules of this place.
pub fn begin(game: &Game<'_>, at: At) {
    if atmosphere::any_hours() {
        let facts = in_game(game, at).and_then(|map| kept(DimensionFacts::of_level(game.level_key()), &map, false));
        let begun = facts.and_then(|facts| pretend(facts, None));
        BEGUN.with_borrow_mut(|all| all.push(begun));
    }
}

pub fn end() {
    if atmosphere::any_hours() {
        drop(BEGUN.with_borrow_mut(Vec::pop));
    }
}

/// A player uses what they hold. When it's a bucket, `pours` finds out where, and all after that is about that place.
pub fn use_begins() {
    if atmosphere::any_hours() {
        let before = HERE.replace(None);
        BEFORE.with_borrow_mut(|all| all.push(before));
        BEGUN.with_borrow_mut(|all| all.push(None));
        USING.set(true);
    }
}

pub fn pours(game: &Game<'_>, at: At) {
    if !USING.get() {
        return;
    }
    let map = in_game(game, at);
    let facts = map.as_ref().and_then(|map| kept(DimensionFacts::of_level(game.level_key()), map, false));
    HERE.set(map);
    if let Some(begun) = facts.and_then(|facts| pretend(facts, None)) {
        BEGUN.with_borrow_mut(|all| {
            if let Some(last) = all.last_mut() {
                *last = Some(begun);
            }
        });
    }
}

pub fn use_ends() {
    if USING.replace(false) {
        end();
        leave();
    }
}

/// A block ticks. True when this did it.
pub fn ticks(level: &mut GameLevel<'_>, ticks: &mut Ticks, at: BlockPos, state: BlockStateId, random: bool) -> bool {
    if !atmosphere::any_hours() || pretends() {
        return false;
    }
    let behaviours = level.behaviours;
    let is = |class: Class| behaviours.data(state).is(class);
    if random && is(Class::TurtleEgg) {
        return turtle_egg(level, ticks, at);
    }
    if ![Class::Ice, Class::FrostedIce, Class::Icicle, Class::Speleothem, Class::NetherPortal].into_iter().any(is) {
        return false;
    }
    let Some(_pretends) = level_facts(level, at).and_then(|facts| pretend(facts, None)) else { return false };
    if random {
        behaviours.random_tick(level, ticks, at);
    } else {
        behaviours.scheduled_block_tick(level, ticks, at);
    }
    true
}

/// The game knows two chances for this: certain at dawn, 1 in 500 at other times. So the dice are looked at first.
fn turtle_egg(level: &mut GameLevel<'_>, ticks: &mut Ticks, at: BlockPos) -> bool {
    use ::horizon_world::level::LevelAccess;
    const ID: &str = "gameplay/turtle_egg_hatch_chance";
    let Some(map) = in_level(level, at) else { return false };
    if attribute(ID).is_none_or(|attribute| map.get(attribute).is_none()) {
        return false;
    }
    let facts = DimensionFacts::of_level(level.dimension.key());
    let dawn = facts.has_timeline("minecraft:day") && (21062..21905).contains(&level.world.day_time.rem_euclid(24000));
    let chance = number(&map, ID, if dawn { 1.0 } else { 0.002 });
    if chance <= 0.0 {
        return true;
    }
    if LevelAccess::random(level).clone().next_float() >= chance {
        LevelAccess::random(level).next_float();
        return true;
    }
    let Some(_pretends) = kept(facts, &map, true).and_then(|facts| pretend(facts, Some(21500))) else { return false };
    level.behaviours.random_tick(level, ticks, at);
    true
}

/// A wet sponge is put down. `WetSpongeBlock.onPlace`. True when this did it.
pub fn sponge(level: &mut GameLevel<'_>, ticks: &mut Ticks, at: BlockPos, state: BlockStateId) -> bool {
    use ::horizon_world::level::{LevelAccess, LevelEvent};
    if !atmosphere::any_hours() || !level.behaviours.data(state).is(Class::WetSponge) {
        return false;
    }
    let Some(facts) = level_facts(level, at) else { return false };
    if facts.water_evaporates == DimensionFacts::of_level(level.dimension.key()).water_evaporates {
        return false;
    }
    if !facts.water_evaporates {
        return true;
    }
    let behaviours = level.behaviours;
    let Some(sponge) = level.registry.default_state("minecraft:sponge") else { return false };
    behaviours.set_block(level, ticks, at, sponge, 3);
    level.emit(LevelEvent::LevelEvent { id: 2009, pos: at, data: 0, source: None });
    let pitch = (1.0 + LevelAccess::random(level).next_float() * 0.2) * 0.7;
    level.emit(LevelEvent::Sound { pos: at, sound: "minecraft:block.wet_sponge.dries".into(), volume: 1.0, pitch });
    true
}

// ------------------------------------------------------------------------------------- what the game keeps per biome

/// Which creatures live in a biome, how many a new chunk gets, and how fast fire burns out there: the game has a list of
/// these for each biome, so the list changes with the hour. `fresh`: whether there are new chunks.
pub fn lists(game: &mut Game<'_>, fresh: bool) {
    struct Made {
        base: Arc<Biomes>,
        said: Vec<(usize, Json, f32, bool)>,
        made: Arc<Biomes>,
    }
    /// The last few: each level can have a list of its own.
    static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());
    if !atmosphere::any_hours() || !game.is_logical_server() {
        return;
    }
    let now = super::fnr_litho_sky::biomes(game).clone();
    let mut made = lock(&MADE);
    let ours = made.iter().find(|made| Arc::ptr_eq(&made.made, &now));
    let base = ours.map_or_else(|| now.clone(), |made| made.base.clone());
    let mut said = Vec::new();
    for (biome, map) in self::said().iter().flat_map(|said| said.iter()) {
        let Some(&number) = base.index.get(biome) else { continue };
        let info = &base.list[usize::from(number)];
        let spawns = attribute("gameplay/natural_mob_spawns").and_then(|attribute| {
            map.get(attribute)?;
            let own = match info.attributes.get(attribute) {
                Some(Entry::Override(Value::Other(json))) => json.clone(),
                Some(Entry::Unported(json)) => json["argument"].clone(),
                _ => Json::Null,
            };
            match map.apply(attribute, &Value::Other(own)) {
                Value::Other(json) => Some(json),
                _ => None,
            }
        });
        let chance = self::number(map, "gameplay/creature_world_gen_spawn_probability", info.creature_probability);
        let burns = flag(map, "gameplay/increased_fire_burnout", info.increased_fire_burnout);
        if spawns.is_some() || (chance, burns) != (info.creature_probability, info.increased_fire_burnout) {
            said.push((usize::from(number), spawns.unwrap_or(Json::Null), chance, burns));
        }
    }
    said.sort_by_key(|said| said.0);
    if let Some(ours) = ours {
        let same = ours.said.len() == said.len()
            && ours.said.iter().zip(&said).all(|(old, new)| {
                // The chance only counts for new chunks, and can be another one in every tick.
                (old.0, &old.1, old.3) == (new.0, &new.1, new.3) && (!fresh || old.2 == new.2)
            });
        if same {
            return;
        }
    } else if said.is_empty() {
        return;
    }
    if said.is_empty() {
        game.world_biomes = Some(base);
        return;
    }
    if let Some(known) = made.iter().find(|made| Arc::ptr_eq(&made.base, &base) && made.said == said) {
        game.world_biomes = Some(known.made.clone());
        return;
    }
    let mut new = Biomes::clone(&base);
    for (number, spawns, chance, burns) in &said {
        let info = &mut new.list[*number];
        (info.creature_probability, info.increased_fire_burnout) = (*chance, *burns);
        if !spawns.is_null() {
            info.spawns = Default::default();
            for (category, list) in spawns["spawns_by_category"].as_object().into_iter().flatten() {
                info.spawns.insert(category.clone(), parse_entries(list));
            }
            info.spawn_costs = parse_costs(&spawns["spawn_costs"]);
        }
    }
    let new = Arc::new(new);
    made.push(Made { base, said, made: new.clone() });
    if made.len() > 8 {
        made.remove(0);
    }
    game.world_biomes = Some(new);
}

// ---------------------------------------------------------------------------------------------- the player's own game

/// Any attribute, for a mod that asks the game for it.
pub fn any(game: &Game<'_>, world: &World, id: &str, at: [f64; 3], below: Option<Value>) -> Option<Value> {
    if !atmosphere::any_hours() {
        return below;
    }
    let below = below?;
    let map = of_place(world, super::fnr_litho_sky::biomes(game), at.map(|part| part.floor() as i32));
    Some(map.and_then(|map| over(&map, id, below.clone())).unwrap_or(below))
}

/// The hand of a clock, and the moon on it.
pub fn clock_item(game: &Game<'_>, sun: &mut f32, moon: &mut i32) {
    let Some(player) = game.player.as_ref().filter(|_| atmosphere::any_hours()) else { return };
    let at = [player.position.x, player.position.y, player.position.z].map(|part| part.floor() as i32);
    let Some(map) = in_game(game, at) else { return };
    *sun = number(&map, "visual/sun_angle", *sun);
    *moon = phase(&map).map_or(*moon, |phase| phase as i32);
}

/// The game has just said of all of them whether they shake, by the rule of the whole level.
pub fn piglins(game: &mut Game<'_>) {
    use ::horizon_client::mobs::Species;
    if !atmosphere::any_hours() {
        return;
    }
    let below = game.dimension_type().piglins_zombify;
    let ill = |mob: &Mob| {
        let at = [mob.position.x, mob.position.y, mob.position.z].map(|part| part.floor() as i32);
        let piglin = matches!(mob.species(), Species::Hoglin | Species::Piglin | Species::PiglinBrute);
        Some(flag(&*in_game(game, at).filter(|_| piglin)?, "gameplay/piglins_zombify", below))
    };
    let new: Vec<Option<bool>> = game.mobs.iter().map(ill).collect();
    for (mob, ill) in game.mobs.iter_mut().zip(new) {
        if let Some(ill) = ill {
            ::horizon_client::mobs::piglin::client_converting(mob, !ill);
        }
    }
}
