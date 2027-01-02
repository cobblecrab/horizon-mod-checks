// The sky, the fog, the sounds and the music of the structure this player is in. In Java that's one more layer in the
// game's list of what decides about them: after the dimension and the biome, before the time of day and the weather. Our
// game makes that list once, so here the biome's place in it gives the biome's answer with ours already over it.
use ::horizon_assets::resource_source::{Resource, ResourceSource};
use ::horizon_client::animate_tick::AnimateContext;
use ::horizon_client::biome::Biomes;
use ::horizon_client::environment::{Environment, Sample, Sky as Drawn};
use ::horizon_client::fog::{FogData, FogInputs, FogType};
use ::horizon_client::music::BackgroundMusic;
use ::horizon_client::particles::ParticleType;
use ::horizon_world::dimension_type::DimensionFacts;
use ::horizon_world::environment_attributes::{ATTRIBUTES, Attribute, AttributeMap, Dynamic, Entry, Kind, Lerp, Value, attribute};
use ::horizon_world::environment_system::BiomeBlend;
use ::mod_lithostitched::atmosphere::{self, Sky};
use ::serde_json::Value as Json;
use ::std::cell::{Cell, RefCell};
use ::std::collections::BTreeMap;
use ::std::rc::Rc;
use ::std::sync::{Arc, Mutex};

use super::fnr_litho_hours::Said;
use crate::game::Game;

/// These two are the same everywhere in a dimension.
const EVERYWHERE: [&str; 2] = ["gameplay/sky_light_level", "gameplay/fast_lava"];

/// What the structures say, read.
struct Told {
    number: u64,
    previous: AttributeMap,
    current: AttributeMap,
}

struct Layer {
    said: Rc<Told>,
    sky: Sky,
}

fn read(json: &::mod_lithostitched::serde_json::Value) -> AttributeMap {
    let mut map = AttributeMap::default();
    let Ok(Json::Object(entries)) = ::serde_json::from_str(&json.to_string()) else { return map };
    for (id, entry) in entries {
        // What a server keeps for itself isn't sent.
        let Some(attribute) = attribute(&id).filter(|attribute| attribute.synced()) else { continue };
        if EVERYWHERE.contains(&attribute.id) {
            continue;
        }
        match Entry::parse(attribute, &entry) {
            Ok(entry) => map.set(attribute, entry),
            Err(error) => ::log::error!("Couldn't parse structure attribute {id}: {error}"),
        }
    }
    map
}

/// Whether this thread is the player's game.
pub fn is_client() -> bool {
    CLIENT.get()
}

/// What there is to show now. `None` nearly always.
fn layer() -> Option<Layer> {
    ::std::thread_local! {
        static SAID: RefCell<Option<Rc<Told>>> = const { RefCell::new(None) };
    }
    let sky = atmosphere::sky()?;
    let said = SAID.with_borrow_mut(|known| match known {
        Some(said) if said.number == sky.number => said.clone(),
        _ => {
            let said = Told { number: sky.number, previous: read(&sky.previous), current: read(&sky.current) };
            known.insert(Rc::new(said)).clone()
        }
    });
    Some(Layer { said, sky })
}

impl Layer {
    /// The entries that count now, and for how much.
    fn entries(&self, attribute: &Attribute) -> impl Iterator<Item = (&Entry, f32)> {
        let come = self.sky.come();
        let old = self.said.previous.get(attribute).filter(|_| self.sky.fading()).map(|entry| (entry, 1.0 - come));
        old.into_iter().chain(self.said.current.get(attribute).map(|entry| (entry, come)))
    }

    fn has(&self, id: &str) -> bool {
        attribute(id).is_some_and(|attribute| self.entries(attribute).next().is_some())
    }

    fn over(&self, attribute: &Attribute, below: Value) -> Value {
        self.entries(attribute).fold(below, |below, (entry, part)| {
            let new = match entry {
                Entry::Unported(entry) => added(&below, entry),
                entry => entry.apply(&below),
            };
            attribute.lerp(Lerp::StateChange, part, &below, &new)
        })
    }

    /// An attribute with the biome's place in the list ours too. `None` when no structure says anything about it.
    fn value(&self, environment: &Environment, id: &str, at: &Sample<'_>) -> Option<Value> {
        let attribute = attribute(id)?;
        self.entries(attribute).next()?;
        // First only look what comes to the biome's place.
        let below = Arc::new(Mutex::new(None));
        let seen = below.clone();
        let look = Dynamic(Arc::new(move |value: &Value| {
            *super::fnr_litho_engine::lock(&seen) = Some(value.clone());
            None
        }));
        let map = AttributeMap::from_entries([(attribute, Entry::Dynamic(look))]);
        environment.value(id, &Sample { blend: None, biome: Some(&map), ..*at });
        let below = super::fnr_litho_engine::lock(&below).take();
        let Some(below) = below else {
            // The biome has no place here, so it says nothing about this. Only with a resource pack that changes the sky.
            return Some(self.over(attribute, environment.value(id, at)?));
        };
        let biome = match (at.blend, at.biome) {
            (Some(blend), _) if attribute.spatially_interpolated() => blend.apply(attribute, &below),
            (_, Some(biome)) => biome.apply(attribute, &below),
            _ => below,
        };
        let map = AttributeMap::from_entries([(attribute, Entry::Override(self.over(attribute, biome)))]);
        environment.value(id, &Sample { blend: None, biome: Some(&map), ..*at })
    }

    fn flag(&self, id: &str, below: bool) -> bool {
        match attribute(id).map(|attribute| self.over(attribute, Value::Bool(below))) {
            Some(Value::Bool(flag)) => flag,
            _ => below,
        }
    }

    fn number(&self, id: &str, below: f32) -> f32 {
        match attribute(id).map(|attribute| attribute.sanitize(self.over(attribute, Value::Float(below)))) {
            Some(Value::Float(number)) => number,
            _ => below,
        }
    }

    /// For what the game keeps in a form of its own: the last thing a structure says about it.
    fn last(&self, id: &str) -> Option<&Json> {
        match self.entries(attribute(id)?).last()?.0 {
            Entry::Override(Value::Other(json)) => Some(json),
            _ => None,
        }
    }
}

/// A list with more in it: `append`, the only change of its kind that a client gets.
fn added(below: &Value, entry: &Json) -> Value {
    let (Value::Other(Json::Array(below)), Some("append")) = (below, entry["modifier"].as_str()) else {
        return below.clone();
    };
    let more = match &entry["argument"] {
        Json::Array(more) => more.clone(),
        one => vec![one.clone()],
    };
    Value::Other(below.iter().cloned().chain(more).collect())
}

// ------------------------------------------------------------------------------------------ a place for every attribute

/// The game only gives a biome a place in the list of an attribute when some biome says something about it. These are the
/// lists with a place for all of them: the same files, and one of a biome that isn't there and says something about every
/// attribute. The files of the real biomes stay out: with them in it, the game reads those and not what a world's data
/// packs or mods make of a biome. The game makes the list of every level out of these.
pub fn with_places() -> Option<&'static Environment> {
    let place = ENTERED.get();
    let mut places = super::fnr_litho_engine::lock(&PLACES);
    let (folder, made) = places.as_mut()?;
    *made[place].get_or_insert_with(|| {
        let name = ["overworld", "the_nether", "the_end"][place];
        let environment = Environment::load_dimension(&with_every_attribute(ResourceSource::directory(folder.clone())), name);
        environment.map_err(|error| ::log::warn!("Lithostitched: no structures in the sky of {name}: {error}")).ok()
            // One for every set of files, so for every set of mods the game is started with.
            .map(|environment| &*Box::leak(Box::new(environment)))
    })
}

::std::thread_local! {
    static ENTERED: Cell<usize> = const { Cell::new(0) };
}

/// The kind of dimension the game is about to make a list for, with these files. It has lists for three.
pub fn entered(folder: &::std::path::Path, dimension: &str) {
    let mut places = super::fnr_litho_engine::lock(&PLACES);
    if !places.as_ref().is_some_and(|(old, _)| old == folder) {
        *places = Some((folder.to_owned(), [None; 3]));
    }
    drop(places);
    ENTERED.set(match dimension {
        "minecraft:the_nether" => 1,
        "minecraft:the_end" => 2,
        _ => 0,
    });
}

type Places = (::std::path::PathBuf, [Option<Option<&'static Environment>>; 3]);
static PLACES: Mutex<Option<Places>> = Mutex::new(None);

/// The client is about to enter a level.
pub fn entering() {
    CLIENT.set(true);
}

fn with_every_attribute(source: ResourceSource) -> ResourceSource {
    let attributes = ATTRIBUTES.iter().filter(|attribute| !EVERYWHERE.contains(&attribute.id));
    let entries = attributes.filter_map(|attribute| {
        let value = match (attribute.kind, attribute.default_value()?) {
            (_, Value::Bool(value)) => value.into(),
            (_, Value::Float(value)) => value.into(),
            (Kind::RgbColor, _) => "#000000".into(),
            (Kind::ArgbColor, _) => "#00000000".into(),
            (_, Value::Other(value)) => value,
            _ => return None,
        };
        Some((format!("minecraft:{}", attribute.id), value))
    });
    let attributes: ::serde_json::Map<String, Json> = entries.collect();
    let text = ::serde_json::json!({ "attributes": attributes }).to_string();
    let name = "data/lithostitched/worldgen/biome/internal/every_attribute.json".to_owned();
    // One list with everything in it: the game doesn't look below a list for what isn't in it.
    let own = source.list_under("data", &["dimension_type", "tags", "timeline"]);
    let mut files: BTreeMap<String, Resource> =
        own.into_iter().map(|file| (file.clone(), Resource::file(source.clone(), file))).collect();
    files.insert(name, Resource::bytes(text.into_bytes()));
    ResourceSource::indexed(files)
}

// ------------------------------------------------------------------------------------------------------- what is drawn

::std::thread_local! {
    static CAMERA: Cell<[f64; 3]> = const { Cell::new([0.0; 3]) };
}

/// Where this frame looks from.
pub fn camera(at: [f64; 3]) {
    CAMERA.set(at);
}

/// What the timelines of the biomes around the eye say in this frame. They come over everything else.
struct Hour {
    around: Vec<(Arc<AttributeMap>, f64)>,
    here: Arc<AttributeMap>,
}

impl Hour {
    fn new(said: &Said, around: &[(&str, f64)], here: &str) -> Self {
        let nothing = Arc::new(AttributeMap::default());
        let read = |biome: &str| said.get(biome).unwrap_or(&nothing).clone();
        Self { around: around.iter().map(|(biome, weight)| (read(biome), *weight)).collect(), here: read(here) }
    }

    /// `None` when they say nothing about it.
    fn over(&self, attribute: &Attribute, below: &Value) -> Option<Value> {
        if !attribute.spatially_interpolated() {
            self.here.get(attribute)?;
            return Some(attribute.sanitize(self.here.apply(attribute, below)));
        }
        self.around.iter().find(|(map, _)| map.get(attribute).is_some())?;
        let mut blend = BiomeBlend::default();
        for (map, weight) in &self.around {
            blend.accumulate(*weight, map);
        }
        Some(attribute.sanitize(blend.apply(attribute, below)))
    }
}

::std::thread_local! {
    static HOUR: RefCell<Option<Hour>> = const { RefCell::new(None) };
}

/// A value after a structure and after the timelines of the biomes.
fn over_all(layer: Option<&Layer>, id: &str, below: Value) -> Value {
    let Some(attribute) = attribute(id) else { return below };
    let value = match layer {
        Some(layer) => layer.over(attribute, below),
        None => below,
    };
    HOUR.with_borrow(|hour| hour.as_ref()?.over(attribute, &value)).unwrap_or(value)
}

fn float_over(layer: Option<&Layer>, id: &str, below: f32) -> f32 {
    match attribute(id).map(|attribute| attribute.sanitize(over_all(layer, id, Value::Float(below)))) {
        Some(Value::Float(number)) => number,
        _ => below,
    }
}

fn anybody_says(layer: Option<&Layer>, id: &str) -> bool {
    let timed = |attribute| {
        HOUR.with_borrow(|hour| hour.as_ref().is_some_and(|hour| hour.around.iter().any(|(map, _)| map.get(attribute).is_some())))
    };
    layer.is_some_and(|layer| layer.has(id)) || attribute(id).is_some_and(timed)
}

/// Every attribute of the sky, with the ones a structure or a biome's own timeline changes. The game has just asked them
/// without.
pub fn sky(game: &Game<'_>, drawn: &mut Drawn, partial: f64) {
    let day_time = game.view_day_time();
    let clock = |name: &str| if name == game.active_clock() { day_time } else { game.named_clock_time(name) };
    let (layer, hours) = (layer(), super::fnr_litho_hours::frame(game, &clock));
    if hours.is_none() {
        HOUR.set(None);
        if layer.is_none() {
            return;
        }
    }
    let environment = game.view_environment();
    let biomes = biomes(game);
    let camera = CAMERA.get();
    let chunks = &game.world.chunks;
    let plains = biomes.id("minecraft:plains");
    let weights = ::horizon_client::biome::gaussian_weights(camera, |x, y, z| {
        chunks.get(&(x >> 2, z >> 2)).map_or(plains, |chunk| chunk.biome(x * 4 + 2, y * 4 + 2, z * 4 + 2))
    });
    let attributes_of = |number: u16| {
        let info = biomes.get(number);
        environment.biome(&info.name).unwrap_or(&info.attributes)
    };
    let nothing = AttributeMap::default();
    let post_of = |number: u16| environment.biome_post(&biomes.get(number).name).unwrap_or(&nothing);
    let (mut blend, mut post) = (BiomeBlend::default(), BiomeBlend::default());
    for (number, weight) in &weights {
        blend.accumulate(*weight, attributes_of(*number));
        if environment.has_biome_post() {
            post.accumulate(*weight, post_of(*number));
        }
    }
    let [x, y, z] = camera.map(|part| part.floor() as i32);
    let here = chunks.get(&(x >> 4, z >> 4)).map_or(0, |chunk| chunk.biome(x, y, z));
    let (rain, thunder) = game.view_weather(partial as f32);
    let at = Sample {
        day_time,
        clock: Some(&clock),
        rain,
        thunder,
        blend: Some(&blend),
        biome: Some(attributes_of(here)),
        post_blend: Some(&post),
        post_biome: Some(post_of(here)),
    };
    let hour = hours.map(|said| {
        let around: Vec<(&str, f64)> = weights.iter().map(|(number, weight)| (&*biomes.get(*number).name, *weight)).collect();
        Hour::new(&said, &around, &biomes.get(here).name)
    });
    let value = |id: &str, own: Value| {
        let new = layer.as_ref().and_then(|layer| layer.value(environment, id, &at));
        let timed = hour.as_ref().zip(attribute(id)).and_then(|(hour, attribute)| hour.over(attribute, new.as_ref().unwrap_or(&own)));
        timed.or(new)
    };
    let rgb = |id: &str, into: &mut [f32; 3]| {
        if let Some(Value::Rgb(colour)) = value(id, Value::Rgb(*into)) {
            *into = colour;
        }
    };
    let argb = |id: &str, into: &mut [f32; 4]| {
        if let Some(Value::Argb(colour)) = value(id, Value::Argb(*into)) {
            *into = colour;
        }
    };
    let float = |id: &str, into: &mut f32| {
        if let Some(Value::Float(number)) = value(id, Value::Float(*into)) {
            *into = number;
        }
    };
    rgb("visual/sky_color", &mut drawn.sky_color);
    rgb("visual/fog_color", &mut drawn.fog_color);
    rgb("visual/sky_light_color", &mut drawn.sky_light_color);
    rgb("visual/block_light_tint", &mut drawn.block_light_tint);
    rgb("visual/ambient_light_color", &mut drawn.ambient_light_color);
    argb("visual/sunrise_sunset_color", &mut drawn.sunrise_color);
    argb("visual/cloud_color", &mut drawn.cloud_color);
    float("visual/sky_light_factor", &mut drawn.sky_light_factor);
    float("visual/sun_angle", &mut drawn.sun_angle);
    float("visual/moon_angle", &mut drawn.moon_angle);
    float("visual/star_angle", &mut drawn.star_angle);
    float("visual/star_brightness", &mut drawn.star_brightness);
    float("visual/fog_start_distance", &mut drawn.fog_start);
    float("visual/fog_end_distance", &mut drawn.fog_end);
    float("visual/cloud_fog_end_distance", &mut drawn.cloud_fog_end);
    float("visual/cloud_height", &mut drawn.cloud_height);
    let phase = value("visual/moon_phase", Value::Other(Json::Null));
    HOUR.set(hour);
    if let Some(Value::Other(phase)) = phase {
        drawn.moon_phase = super::fnr_litho_hours::PHASES.iter().position(|name| phase == *name).unwrap_or(0) as u32;
    }
}

/// The colour of the water around the eye. The game asks nobody but the biome.
pub fn water_colour(biome: [f32; 3]) -> [f32; 3] {
    match over_all(layer().as_ref(), "visual/water_fog_color", Value::Rgb(biome)) {
        Value::Rgb(colour) => colour,
        _ => biome,
    }
}

/// The distances that the game has fixed numbers for.
pub fn fog(mut fog: FogData, input: &FogInputs<'_>) -> FogData {
    let layer = layer();
    let layer = layer.as_ref();
    if layer.is_none() && HOUR.with_borrow(Option::is_none) {
        return fog;
    }
    if input.blindness.is_some() || input.darkness.is_some() {
        return fog;
    }
    match input.fog_type {
        FogType::Water if input.fluid_fog.water.is_none() => {
            fog.environmental_start = float_over(layer, "visual/water_fog_start_distance", fog.environmental_start);
            if anybody_says(layer, "visual/water_fog_end_distance") {
                // The biome's own distance is in there already, and so is how well the eye sees under water.
                fog.environmental_end = float_over(layer, "visual/water_fog_end_distance", fog.environmental_end);
                (fog.sky_end, fog.cloud_end) = (fog.environmental_end, fog.environmental_end);
            }
        }
        FogType::Atmospheric if !input.boss_world_fog && anybody_says(layer, "visual/sky_fog_end_distance") => {
            let far = (input.render_distance_chunks * 16) as f32;
            fog.sky_end = far.min(float_over(layer, "visual/sky_fog_end_distance", 512.0));
        }
        _ => {}
    }
    fog
}

// ------------------------------------------------------------------------------------------------------- what is heard

/// What a biome's own timeline makes of something that the game keeps in a form of its own. Those change no part of it.
fn timed(map: &AttributeMap, id: &str) -> Option<Json> {
    let attribute = attribute(id)?;
    map.get(attribute)?;
    match map.apply(attribute, &Value::Other(Json::Null)) {
        Value::Other(json) => Some(json),
        _ => None,
    }
}

/// Java asks for the music where the camera is, so in the biome of this frame.
pub fn music((mut music, mut volume): (BackgroundMusic, f32)) -> (BackgroundMusic, f32) {
    let layer = layer();
    let hour = HOUR.with_borrow(|hour| timed(&hour.as_ref()?.here, "audio/background_music"));
    if let Some(new) = hour.as_ref().or_else(|| layer.as_ref()?.last("audio/background_music")) {
        let part = |name: &str| ::mod_api::client::music::Music::parse(&new[name]);
        music = BackgroundMusic { default: part("default"), creative: part("creative"), underwater: part("underwater") };
    }
    if anybody_says(layer.as_ref(), "audio/music_volume") {
        volume = float_over(layer.as_ref(), "audio/music_volume", volume);
    }
    (music, volume)
}

/// How loud the music manager plays: under nothing it lets the music that plays end.
pub fn volume(volume: f32) -> f32 {
    if atmosphere::sky().is_some_and(|sky| sky.stops_music()) { -1.0 } else { volume }
}

/// Around the player's feet, in this biome.
pub fn sounds(sounds: ::horizon_client::ambience::AmbientSounds, biome: &str) -> ::horizon_client::ambience::AmbientSounds {
    let layer = layer();
    let hour = super::fnr_litho_hours::of_biome(biome).and_then(|map| timed(&map, "audio/ambient_sounds"));
    match hour.as_ref().or_else(|| layer.as_ref()?.last("audio/ambient_sounds")) {
        Some(new) => ::horizon_client::ambience::AmbientSounds::parse(new),
        None => sounds,
    }
}

// ----------------------------------------------------------------------------------------------- what happens around you

pub fn biomes<'a>(game: &'a Game<'_>) -> &'a Arc<Biomes> {
    match &game.world_biomes {
        Some(biomes) => biomes,
        None => game.res.biomes(),
    }
}

/// Whether something is so at the player's eye, in the whole list. `None` when no structure says anything about it.
fn at_eye(game: &Game<'_>, id: &str) -> Option<bool> {
    let layer = layer().filter(|layer| layer.has(id))?;
    let eye = game.eye_position()?.map(|part| part.floor() as i32);
    let (environment, (rain, thunder), day_time) = game.level_environment_in(&game.world, game.dim);
    let nothing = AttributeMap::default();
    let chunk = game.world.chunks.get(&(eye[0] >> 4, eye[2] >> 4));
    let biome = chunk.map_or(&nothing, |chunk| &biomes(game).get(chunk.biome(eye[0], eye[1], eye[2])).attributes);
    let clock = |name: &str| game.named_clock_time(name);
    let at = Sample { day_time, clock: Some(&clock), rain, thunder, biome: Some(biome), ..Sample::default() };
    match layer.value(environment, id, &at)? {
        Value::Bool(flag) => Some(flag),
        _ => None,
    }
}

::std::thread_local! {
    /// Whether fireflies sing and creakings walk where this player's eye is, and the world's biomes with what a structure
    /// lets float in the air.
    static EYE: RefCell<(Option<bool>, Option<bool>, Option<Arc<Biomes>>)> = const { RefCell::new((None, None, None)) };
    /// What the timelines of the biome there say.
    static BY_THE_HOUR: RefCell<Option<Arc<AttributeMap>>> = const { RefCell::new(None) };
}

pub fn eye(game: &Game<'_>) {
    CLIENT.set(true);
    BY_THE_HOUR.set(None);
    if let Some(eye) = game.eye_position().map(|part| part.map(|part| part.floor() as i32)) {
        BY_THE_HOUR.set(super::fnr_litho_hours::of_place(&game.world, biomes(game), eye));
    }
    let found = match layer() {
        Some(layer) => (
            at_eye(game, "audio/firefly_bush_sounds"),
            at_eye(game, "gameplay/creaking_active"),
            with_particles(Some(&layer), biomes(game)),
        ),
        None => (None, None, with_particles(None, biomes(game))),
    };
    EYE.set(found);
}

/// What the game knows about the blocks around you, with what a structure says about them.
pub fn around<'a>(own: &AnimateContext<'a>, biomes: &'a mut Option<Arc<Biomes>>) -> Option<AnimateContext<'a>> {
    let (fireflies, creaking, new) = EYE.with_borrow(Clone::clone);
    let hour = BY_THE_HOUR.with_borrow(Clone::clone);
    if layer().is_none() && new.is_none() && hour.is_none() {
        return None;
    }
    let flag = |id: &str, below: bool| hour.as_ref().map_or(below, |map| super::fnr_litho_hours::flag(map, id, below));
    *biomes = new;
    Some(AnimateContext {
        firefly_bush_sounds: flag("audio/firefly_bush_sounds", fireflies.unwrap_or(own.firefly_bush_sounds)),
        creaking_active: flag("gameplay/creaking_active", creaking.unwrap_or(own.creaking_active)),
        ultrawarm: flag("gameplay/water_evaporates", own.ultrawarm),
        biomes: biomes.as_deref().unwrap_or(own.biomes),
        ..*own
    })
}

/// The biomes with other little things in the air, while a structure or a timeline says so.
fn with_particles(layer: Option<&Layer>, biomes: &Arc<Biomes>) -> Option<Arc<Biomes>> {
    ::std::thread_local! {
        /// The biomes, what each was told, and the biomes after that.
        static MADE: RefCell<Option<(Arc<Biomes>, Vec<(usize, Json)>, Arc<Biomes>)>> = const { RefCell::new(None) };
    }
    let attribute = attribute("visual/ambient_particles")?;
    let layer = layer.filter(|layer| layer.has(attribute.id));
    if layer.is_none() && !atmosphere::any_hours() {
        return None;
    }
    let mut said = Vec::new();
    for (number, biome) in biomes.list.iter().enumerate() {
        let hour = super::fnr_litho_hours::of_biome(&biome.name).filter(|map| map.get(attribute).is_some());
        if layer.is_none() && hour.is_none() {
            continue;
        }
        let own = match biome.attributes.get(attribute) {
            Some(Entry::Override(value)) => value.clone(),
            Some(Entry::Unported(entry)) => Value::Other(entry["argument"].clone()),
            _ => Value::Other(Json::Array(Vec::new())),
        };
        let value = layer.map_or_else(|| own.clone(), |layer| layer.over(attribute, own.clone()));
        let value = hour.map_or_else(|| value.clone(), |map| map.apply(attribute, &value));
        if let Value::Other(list) = value {
            said.push((number, list));
        }
    }
    if said.is_empty() {
        return None;
    }
    let same = |(old, other, _): &&(Arc<Biomes>, Vec<(usize, Json)>, _)| Arc::ptr_eq(old, biomes) && *other == said;
    if let Some(new) = MADE.with_borrow(|made| made.as_ref().filter(same).map(|(.., new)| new.clone())) {
        return Some(new);
    }
    let mut new = Biomes::clone(biomes);
    for (number, list) in &said {
        let one = |entry: &Json| {
            let kind = ParticleType::from_name(entry["particle"]["type"].as_str()?)?;
            Some((kind, entry["probability"].as_f64().unwrap_or(0.0) as f32))
        };
        new.list[*number].ambient_particles = match list {
            Json::Array(list) => list.iter().filter_map(one).collect(),
            entry => one(entry).into_iter().collect(),
        };
    }
    let new = Arc::new(new);
    MADE.set(Some((biomes.clone(), said, new.clone())));
    Some(new)
}

::std::thread_local! {
    /// Whether this thread is the player's game. A server in the same program asks the same question for itself.
    static CLIENT: Cell<bool> = const { Cell::new(false) };
}

/// The dimension as the player's game sees it in a structure: whether water dries up, and whether piglins fall ill.
pub fn dimension(facts: &DimensionFacts) -> &DimensionFacts {
    if !CLIENT.get() {
        return facts;
    }
    /// There are at most four per dimension of each world, and only when there is such a structure.
    static MADE: Mutex<Vec<(usize, &'static DimensionFacts)>> = Mutex::new(Vec::new());
    let Some(layer) = layer() else { return facts };
    let water = layer.flag("gameplay/water_evaporates", facts.water_evaporates);
    let piglins = layer.flag("gameplay/piglins_zombify", facts.piglins_zombify);
    if (water, piglins) == (facts.water_evaporates, facts.piglins_zombify) {
        return facts;
    }
    let mut made = super::fnr_litho_engine::lock(&MADE);
    let place = ::std::ptr::from_ref(facts) as usize;
    let same = |(other, new): &&(usize, &'static DimensionFacts)| {
        *other == place && new.id == facts.id && (new.water_evaporates, new.piglins_zombify) == (water, piglins)
    };
    if let Some((_, new)) = made.iter().find(same) {
        return new;
    }
    let mut new = facts.clone();
    (new.water_evaporates, new.piglins_zombify) = (water, piglins);
    let new: &'static DimensionFacts = Box::leak(Box::new(new));
    made.push((place, new));
    new
}
