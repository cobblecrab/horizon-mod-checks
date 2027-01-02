//! Lays out structures that are put together from pieces: villages, bastions, and those of other mods. This is the
//! original's `AlternateJigsawGenerator`. It stands in for the game's own, also for the game's own structures.
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde_json::{Value, json};

use crate::json::{Read, array, bool_or_else, field, full, id, int, int_or, int_range, ours, text, weighted};
use crate::land::{At, Dice, Ints, Maker, Plan, Side, Top};
use crate::placement::Condition;
use crate::random::Legacy;

/// Beside a piece that a modifier put in a pool: which one of which modifier.
pub const ADDED: &str = "lithostitched:added";

const NO_POOL: &str = "minecraft:empty";

/// A box of whole blocks, with both corners in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub low: At,
    pub high: At,
}

impl Area {
    pub fn holds(&self, at: At) -> bool {
        (0..3).all(|n| self.low[n] <= at[n] && at[n] <= self.high[n])
    }

    fn inside(&self, outer: &Self) -> bool {
        (0..3).all(|n| outer.low[n] <= self.low[n] && self.high[n] <= outer.high[n])
    }

    fn touches(&self, other: &Self) -> bool {
        (0..3).all(|n| self.low[n] <= other.high[n] && other.low[n] <= self.high[n])
    }

    fn lift(&mut self, by: i32) {
        self.low[1] += by;
        self.high[1] += by;
    }

    fn tall(&self) -> i32 {
        self.high[1] - self.low[1] + 1
    }
}

/// How a piece is turned, in the game's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    None,
    Clockwise90,
    Clockwise180,
    Counterclockwise90,
}

impl Turn {
    pub const ALL: [Self; 4] = [Self::None, Self::Clockwise90, Self::Clockwise180, Self::Counterclockwise90];

    /// `StructureTemplate.transform` around the corner the piece hangs on.
    pub fn place(self, [x, y, z]: At) -> At {
        match self {
            Self::None => [x, y, z],
            Self::Clockwise90 => [-z, y, x],
            Self::Clockwise180 => [-x, y, -z],
            Self::Counterclockwise90 => [z, y, -x],
        }
    }

    pub fn side(self, side: Side) -> Side {
        let Some(place) = Side::AROUND.iter().position(|one| *one == side) else { return side };
        Side::AROUND[(place + self as usize) % 4]
    }
}

/// A jigsaw block of a piece.
#[derive(Clone, Debug)]
pub struct Jigsaw {
    pub at: At,
    pub front: Side,
    pub top: Side,
    pub rollable: bool,
    pub name: Arc<str>,
    pub pool: Arc<str>,
    pub target: Arc<str>,
    pub placement_priority: i32,
    pub selection_priority: i32,
}

impl Jigsaw {
    /// The block in front of it.
    fn ahead(&self) -> At {
        let step = self.front.step();
        std::array::from_fn(|n| self.at[n] + step[n])
    }

    /// `JigsawBlock.canAttach`.
    fn takes(&self, other: &Self) -> bool {
        self.front == other.front.opposite() && (self.rollable || self.top == other.top) && self.target == other.name
    }

    fn turned(&self, turn: Turn) -> Self {
        Self { at: turn.place(self.at), front: turn.side(self.front), top: turn.side(self.top), ..self.clone() }
    }
}

/// A saved building, as far as it matters for where things go.
pub struct Template {
    size: At,
    /// The jigsaw blocks of each of its palettes, for each way it can be turned.
    palettes: Vec<[Vec<Jigsaw>; 4]>,
}

impl Template {
    pub fn new(size: At, palettes: Vec<Vec<Jigsaw>>) -> Self {
        let turned = |all: &Vec<Jigsaw>| Turn::ALL.map(|turn| all.iter().map(|one| one.turned(turn)).collect());
        Self { size, palettes: palettes.iter().map(turned).collect() }
    }

    fn area(&self, at: At, turn: Turn) -> Area {
        let far = turn.place(self.size.map(|length| length - 1));
        Area { low: std::array::from_fn(|n| at[n] + far[n].min(0)), high: std::array::from_fn(|n| at[n] + far[n].max(0)) }
    }

    /// `getShuffledJigsawBlocks`.
    fn jigsaws(&self, at: At, turn: Turn, dice: &mut dyn Dice) -> Vec<Jigsaw> {
        if self.palettes.is_empty() {
            return Vec::new();
        }
        let picked = Legacy::for_place(at).below(self.palettes.len() as i32) as usize;
        let mut all = self.palettes[picked][turn as usize].clone();
        for one in &mut all {
            one.at = std::array::from_fn(|n| one.at[n] + at[n]);
        }
        shuffle(&mut all, dice);
        all.sort_by_key(|one| std::cmp::Reverse(one.selection_priority));
        all
    }
}

/// Finds the game's saved buildings.
pub trait Templates {
    fn template(&self, name: &str) -> Arc<Template>;
}

enum Form {
    /// The empty one: nothing may come here.
    Empty,
    /// The empty one inside another. That one has no jigsaw blocks, so it never fits.
    Hollow,
    Building(Arc<Template>),
    /// A feature: one jigsaw block that looks down.
    Dot { name: Arc<str>, target: Arc<str> },
    /// Several in the same place. The jigsaw blocks of the first one count.
    Several(Vec<Form>),
}

impl Form {
    fn read(templates: &dyn Templates, value: &Value) -> Read<Self> {
        let kind = text(value, "element_type")?;
        let named = |key: &str, usual: &str| {
            Arc::from(value.get(key).and_then(Value::as_str).map_or_else(|| full(usual), full))
        };
        Ok(match full(kind).as_str() {
            "minecraft:empty_pool_element" => Self::Empty,
            "minecraft:single_pool_element" | "minecraft:legacy_single_pool_element" => {
                Self::Building(templates.template(&id(value, "location")?))
            }
            "minecraft:feature_pool_element" => Self::Dot { name: full("bottom").into(), target: full("empty").into() },
            "lithostitched:feature" => {
                Self::Dot { name: named("jigsaw_name", "bottom"), target: named("target_name", "empty") }
            }
            "minecraft:list_pool_element" => {
                let all = array(value, "elements")?;
                if all.is_empty() {
                    return Err("Elements are empty".into());
                }
                Self::Several(all.iter().map(|one| Self::read(templates, one)).collect::<Read<_>>()?)
            }
            "lithostitched:delegating" | "lithostitched:guaranteed" | "lithostitched:limited" => {
                match Self::read(templates, field(value, "delegate")?)? {
                    Self::Empty => Self::Hollow,
                    inner => inner,
                }
            }
            other => return Err(format!("Unknown pool element {other}")),
        })
    }

    fn area(&self, at: At, turn: Turn) -> Area {
        match self {
            Self::Building(template) => template.area(at, turn),
            Self::Several(all) => {
                let real = all.iter().filter(|one| !matches!(one, Self::Empty)).map(|one| one.area(at, turn));
                let all = real.reduce(|a, b| Area {
                    low: std::array::from_fn(|n| a.low[n].min(b.low[n])),
                    high: std::array::from_fn(|n| a.high[n].max(b.high[n])),
                });
                all.unwrap_or(Area { low: at, high: at })
            }
            _ => Area { low: at, high: at },
        }
    }

    fn jigsaws(&self, at: At, turn: Turn, dice: &mut dyn Dice) -> Vec<Jigsaw> {
        match self {
            Self::Empty | Self::Hollow => Vec::new(),
            Self::Building(template) => template.jigsaws(at, turn, dice),
            Self::Several(all) => all[0].jigsaws(at, turn, dice),
            Self::Dot { name, target } => vec![Jigsaw {
                at,
                front: Side::Down,
                top: Side::South,
                rollable: true,
                name: name.clone(),
                pool: NO_POOL.into(),
                target: target.clone(),
                placement_priority: 0,
                selection_priority: 0,
            }],
        }
    }
}

/// What the original can add to a piece in a pool.
struct Extra {
    name: Option<String>,
    /// Which piece of which modifier it is.
    added: Option<String>,
    condition: Option<Condition>,
    depth: Option<(i32, i32)>,
    forced: Option<i32>,
    most: Option<i32>,
    /// It may stand in others.
    may_overlap: bool,
    /// Others may stand in it.
    may_be_overlapped: bool,
    top: Top,
    terrain: Option<String>,
}

/// One entry of a pool.
pub struct Element {
    form: Form,
    /// Whether it keeps its form, and doesn't follow the ground.
    pub rigid: bool,
    extra: Option<Extra>,
    /// The game's own piece in it, as it's saved.
    pub saved: Value,
}

impl Element {
    fn read(tools: Tools, value: &Value) -> Read<Self> {
        let kind = text(value, "element_type")?;
        let added = value.get(ADDED).and_then(Value::as_str).map(str::to_owned);
        let extra = match ours(kind) {
            Some("delegating") => {
                let extra = Extra {
                    name: value.get("name").map(|_| id(value, "name")).transpose()?,
                    added,
                    condition: value.get("condition").map(|one| Condition::read(tools.maker, one)).transpose()?,
                    depth: value.get("allowed_depth").map(int_range).transpose()?,
                    forced: count(value, "forced_count", 1)?,
                    most: count(value, "max_count", 0)?,
                    may_overlap: bool_or_else(value, "allow_bounding_box_collisions", false),
                    may_be_overlapped: bool_or_else(value, "other_pieces_can_intersect", false),
                    top: match value.get("terrain_matching_heightmap") {
                        Some(top) => Top::read(top.as_str().ok_or("terrain_matching_heightmap: not a string")?)?,
                        None => Top::WorldSurfaceWg,
                    },
                    terrain: value.get("override_terrain_adaptation").and_then(Value::as_str).map(str::to_owned),
                };
                if extra.forced.is_some() && extra.most.is_some() {
                    return Err("forced_count and max_count cannot both be present.".into());
                }
                Some(extra)
            }
            Some(old @ ("guaranteed" | "limited")) => {
                let (forced, most) = match old {
                    "guaranteed" => (Some(count(value, "count", 1)?.ok_or("count is missing")?), None),
                    _ => (None, Some(count(value, "limit", 1)?.ok_or("limit is missing")?)),
                };
                Some(Extra {
                    name: None,
                    added,
                    condition: None,
                    depth: count(value, "min_depth", 0)?.map(|least| (least, i32::MAX)),
                    forced,
                    most,
                    may_overlap: false,
                    may_be_overlapped: false,
                    top: Top::WorldSurfaceWg,
                    terrain: None,
                })
            }
            _ => None,
        };
        // Of one inside another only the outer one counts, and for its form the game's own piece in them.
        let mut own = value;
        while matches!(own["element_type"].as_str().and_then(ours), Some("delegating" | "guaranteed" | "limited")) {
            own = field(own, "delegate")?;
        }
        let form = Form::read(tools.templates, value)?;
        let rigid = match own.get("projection").and_then(Value::as_str) {
            Some("rigid") => true,
            Some("terrain_matching") => false,
            None if matches!(form, Form::Empty | Form::Hollow) => false,
            other => return Err(format!("Unknown projection {other:?}")),
        };
        Ok(Self { form, rigid, extra, saved: saved(tools, own) })
    }

    fn area(&self, at: At, turn: Turn) -> Area {
        self.form.area(at, turn)
    }

    fn jigsaws(&self, at: At, turn: Turn, dice: &mut dyn Dice) -> Vec<Jigsaw> {
        self.form.jigsaws(at, turn, dice)
    }

    fn is_empty(&self) -> bool {
        matches!(self.form, Form::Empty)
    }

    fn may_be_overlapped(&self) -> bool {
        self.extra.as_ref().is_some_and(|extra| extra.may_be_overlapped)
    }

    /// How the ground goes along with it, instead of what the structure says.
    pub fn terrain(&self) -> Option<&str> {
        self.extra.as_ref()?.terrain.as_deref()
    }
}

fn count(value: &Value, key: &str, least: i32) -> Read<Option<i32>> {
    match value.get(key).map(int).transpose()? {
        Some(count) if count < least => Err(format!("{key}: Value must be at least {least}: {count}")),
        count => Ok(count),
    }
}

/// The piece in words the game knows. How it was chosen no longer matters.
fn saved(tools: Tools, element: &Value) -> Value {
    let mut element = element.clone();
    let kind = element["element_type"].as_str().map(full).unwrap_or_default();
    match kind.as_str() {
        "lithostitched:delegating" | "lithostitched:guaranteed" | "lithostitched:limited" => saved(tools, &element["delegate"]),
        "lithostitched:feature" => {
            let mut new = json!({"element_type": "minecraft:feature_pool_element"});
            for key in ["feature", "projection"] {
                new[key] = element[key].take();
            }
            new
        }
        "minecraft:list_pool_element" => {
            for one in element.get_mut("elements").and_then(Value::as_array_mut).into_iter().flatten() {
                *one = saved(tools, one);
            }
            element
        }
        // This mod puts it down itself, by way of a feature that knows which building it is.
        "minecraft:single_pool_element" | "minecraft:legacy_single_pool_element" if (tools.ours)(&element["processors"]) => json!({
            "element_type": "minecraft:feature_pool_element",
            "feature": part_name(&element),
            "projection": element["projection"],
        }),
        _ => element,
    }
}

/// The name of the feature that puts down a building this mod has to put down itself.
pub fn part_name(element: &Value) -> String {
    // FNV-1a: the same in every version of this mod, because a saved world holds these names.
    let hash = element.to_string().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{PART}/{hash:016x}")
}

pub const PART: &str = "lithostitched:internal/piece";

/// Where a pool goes on when nothing in it fits.
#[derive(Clone)]
enum Held {
    Named(String),
    /// One that is written out in the other's file, which has no name.
    Inside(Arc<Pool>),
}

/// Pieces to choose from.
pub struct Pool {
    entries: Vec<(Arc<Element>, i32)>,
    /// All weights together.
    total: i32,
    fallback: Held,
    tallest: OnceLock<i32>,
}

impl Pool {
    fn read(tools: Tools, value: &Value) -> Read<Self> {
        let mut entries = Vec::new();
        for entry in array(value, "elements")? {
            let weight = int(field(entry, "weight")?)?;
            if !(1..=150).contains(&weight) {
                return Err(format!("weight: Value {weight} outside of range [1:150]"));
            }
            entries.push((Arc::new(Element::read(tools, field(entry, "element")?)?), weight));
        }
        let fallback = match field(value, "fallback")? {
            Value::String(name) => Held::Named(full(name)),
            inside => Held::Inside(Arc::new(Self::read(tools, inside)?)),
        };
        let total = entries.iter().map(|(_, weight)| weight).sum();
        Ok(Self { entries, total, fallback, tallest: OnceLock::new() })
    }

    /// `getRandomTemplate`.
    fn one(&self, dice: &mut dyn Dice) -> Option<Arc<Element>> {
        if self.total == 0 {
            return None;
        }
        Some(self.entries[self.entry(dice.below(self.total))].0.clone())
    }

    /// The entry that a place in the game's list belongs to. It has each entry as often as it weighs.
    fn entry(&self, mut place: i32) -> usize {
        self.entries
            .iter()
            .position(|(_, weight)| {
                place -= weight;
                place < 0
            })
            .unwrap_or(0)
    }

    /// `getShuffledTemplates`.
    fn shuffled(&self, dice: &mut dyn Dice) -> Vec<Arc<Element>> {
        let copies = self.entries.iter().flat_map(|(element, weight)| std::iter::repeat_n(element, *weight as usize));
        let mut all: Vec<Arc<Element>> = copies.cloned().collect();
        shuffle(&mut all, dice);
        all
    }

    /// The original's own order: each entry once, a heavy one more likely early, and those that must come first of all.
    fn by_weight(&self, dice: &mut dyn Dice) -> Vec<Arc<Element>> {
        let mut all: Vec<(f64, &Arc<Element>)> = Vec::with_capacity(self.entries.len());
        for (element, weight) in &self.entries {
            let forced = element.extra.as_ref().is_some_and(|extra| extra.forced.is_some());
            let drawn = f64::from(dice.float());
            all.push((-drawn.powf(f64::from(1.0 / *weight as f32)) + if forced { -2.0 } else { 0.0 }, element));
        }
        all.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        all.into_iter().map(|(_, element)| element.clone()).collect()
    }

    /// `getMaxSize`: how tall its tallest piece is.
    fn tallest(&self) -> i32 {
        *self.tallest.get_or_init(|| {
            let real = self.entries.iter().filter(|(element, _)| !element.is_empty());
            real.map(|(element, _)| element.area([0; 3], Turn::None).tall()).max().unwrap_or(0)
        })
    }
}

/// `Util.shuffle`.
pub fn shuffle<T>(list: &mut [T], dice: &mut dyn Dice) {
    for left in (2..=list.len()).rev() {
        let other = dice.below(left as i32) as usize;
        list.swap(left - 1, other);
    }
}

/// A world's pools. Each is read when it's needed for the first time.
#[derive(Default)]
pub struct Pools {
    texts: BTreeMap<String, String>,
    read: Mutex<HashMap<String, Option<Arc<Pool>>>>,
}

impl Pools {
    pub fn new(texts: BTreeMap<String, String>) -> Self {
        Self { texts, read: Mutex::default() }
    }

    fn get(&self, tools: Tools, name: &str) -> Option<Arc<Pool>> {
        let known = || self.read.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pool) = known().get(name) {
            return pool.clone();
        }
        let pool = self.texts.get(name).and_then(|text| {
            let value: Value = serde_json::from_str(text).ok()?;
            Pool::read(tools, &value)
                .map_err(|error| (tools.warn)(format!("template pool {name} is left out: {error}")))
                .ok()
        });
        // The first one stays when two threads read it at once: pieces are counted by which one they are.
        known().entry(name.to_owned()).or_insert_with(|| pool.map(Arc::new)).clone()
    }
}

#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub maker: &'a dyn Maker,
    pub templates: &'a dyn Templates,
    /// Writes a line in the game's log.
    /// Whether this mod has to put down buildings with these processors itself.
    pub ours: &'a dyn Fn(&Value) -> bool,
    pub warn: fn(String),
}

/// How the first piece finds its height.
#[derive(Clone, Copy, Debug)]
enum Start {
    AsDrawn,
    OnTop(Top),
    /// The next change from open to solid, up (1) or down (-1).
    Snap(i32),
}

/// `size` and the rest of a structure's file, without its height and its biomes.
pub struct Config {
    start: Value,
    pool: OnceLock<Option<Arc<Pool>>>,
    first_jigsaw: Option<String>,
    size: Arc<dyn Ints>,
    fixed_rotation: bool,
    expansion_hack: bool,
    begin: Start,
    across: i32,
    vertical: i32,
    aliases: Vec<Value>,
    /// How far it stays from the bottom and the top of the world.
    padding: [i32; 2],
    pub waterlogging: bool,
    /// One of the game's own kind.
    vanilla: bool,
    /// The original's setting `breaks_seed_parity`.
    breaks_parity: bool,
}

/// A number for both, or one each.
fn pair(value: &Value, first: &str, second: &str, defaults: [i32; 2]) -> Read<[i32; 2]> {
    match value {
        Value::Object(_) => Ok([int_or(value, first, defaults[0])?, int_or(value, second, defaults[1])?]),
        one => Ok([int(one)?; 2]),
    }
}

impl Config {
    pub fn read(maker: &dyn Maker, value: &Value, vanilla: bool, breaks_parity: bool) -> Read<Self> {
        let size = maker.ints(field(value, "size")?)?;
        let largest = if vanilla { 20 } else { 128 };
        if size.least() < 0 || size.most() > largest {
            return Err(format!("size: outside of range [0:{largest}]"));
        }
        let on_top = |name: &Value| Top::read(name.as_str().ok_or("Not a heightmap")?).map(Start::OnTop);
        let begin = match (value.get("project_start_to_heightmap"), value.get("start_projection").filter(|_| !vanilla)) {
            (Some(top), _) => on_top(top)?,
            (None, Some(Value::String(name))) if name == "ceiling" => Start::Snap(1),
            (None, Some(Value::String(name))) if name == "floor" => Start::Snap(-1),
            (None, Some(top)) => on_top(top)?,
            (None, None) => Start::AsDrawn,
        };
        // Without a number for up and down it's the largest height a world can have.
        let reach = field(value, "max_distance_from_center")?;
        let [across, vertical] = pair(reach, "horizontal", "vertical", [0, 4064])?;
        let edge = if value.get("terrain_adaptation").and_then(Value::as_str).is_none_or(|kind| kind == "none") { 0 } else { 12 };
        if !(1..=128).contains(&across) || !(1..=4064).contains(&vertical) || across + edge > 128 {
            return Err("Structure size including terrain adaptation must not exceed 128".into());
        }
        Ok(Self {
            start: field(value, "start_pool")?.clone(),
            pool: OnceLock::new(),
            first_jigsaw: value.get("start_jigsaw_name").map(|_| id(value, "start_jigsaw_name")).transpose()?,
            size,
            fixed_rotation: !vanilla && bool_or_else(value, "fixed_rotation", false),
            expansion_hack: field(value, "use_expansion_hack")?.as_bool().ok_or("use_expansion_hack: not a boolean")?,
            begin,
            across,
            vertical,
            aliases: value.get("pool_aliases").and_then(Value::as_array).cloned().unwrap_or_default(),
            padding: value.get("dimension_padding").map_or(Ok([0; 2]), |one| pair(one, "bottom", "top", [0; 2]))?,
            waterlogging: value.get("liquid_settings").and_then(Value::as_str) != Some("ignore_waterlogging"),
            vanilla,
            breaks_parity,
        })
    }
}

/// `PoolAliasLookup.create`: which pool stands for which, in this one place.
fn aliases(list: &[Value], at: At, seed: i64, warn: fn(String)) -> HashMap<String, String> {
    fn add(one: &Value, dice: &mut Legacy, all: &mut HashMap<String, String>) -> Read<()> {
        let kind = text(one, "type")?;
        if ours(kind) == Some("internal/random_entries") {
            let pools = array(one, "pools")?;
            let entries = pools.first().and_then(Value::as_array).ok_or("pools: empty")?;
            if entries.is_empty() {
                return Err("pools: a set without pools".into());
            }
            let picked = dice.below(entries.len() as i32) as usize;
            for (alias, pool) in array(one, "aliases")?.iter().zip(pools) {
                if let (Some(alias), Some(pool)) = (alias.as_str(), pool[picked].as_str()) {
                    all.insert(full(alias), full(pool));
                }
            }
            return Ok(());
        }
        match full(kind).as_str() {
            "minecraft:direct" => {
                all.insert(id(one, "alias")?, id(one, "target")?);
            }
            "minecraft:random" => {
                if let Some(target) = pick(&weighted(field(one, "targets")?)?, dice) {
                    all.insert(id(one, "alias")?, full(target.as_str().ok_or("targets: not a pool")?));
                }
            }
            "minecraft:random_group" => {
                for one in pick(&weighted(field(one, "groups")?)?, dice).and_then(Value::as_array).into_iter().flatten() {
                    add(one, dice, all)?;
                }
            }
            other => return Err(format!("Unknown pool alias {other}")),
        }
        Ok(())
    }
    let mut all = HashMap::new();
    if !list.is_empty() {
        let mut dice = Legacy::at_place(seed, at);
        for one in list {
            if let Err(error) = add(one, &mut dice, &mut all) {
                warn(format!("a pool alias: {error}"));
            }
        }
    }
    all
}

/// `WeightedList.getRandom`.
fn pick<'a>(entries: &'a [(Value, i32)], dice: &mut Legacy) -> Option<&'a Value> {
    let total: i32 = entries.iter().map(|(_, weight)| weight).sum();
    if total == 0 {
        return None;
    }
    let mut left = dice.below(total);
    let found = entries.iter().find(|(_, weight)| {
        left -= weight;
        left < 0
    });
    found.map(|(value, _)| value)
}

/// What the generator would make where the structure comes.
pub trait Site: Plan {
    fn bottom(&self) -> i32;
    /// The highest place a block can be.
    fn top(&self) -> i32;
    /// Which blocks of a column are solid, from the bottom up.
    fn solid(&mut self, x: i32, z: i32) -> Vec<bool>;
    /// For the conditions of pieces.
    fn plan(&mut self) -> &mut dyn Plan;
}

/// Where another piece is joined on, for the ground around them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Junction {
    pub x: i32,
    pub ground: i32,
    pub z: i32,
    pub drop: i32,
    pub rigid: bool,
}

pub struct Piece {
    pub element: Arc<Element>,
    pub at: At,
    pub turn: Turn,
    pub area: Area,
    /// `groundLevelDelta`.
    pub ground: i32,
    pub junctions: Vec<Junction>,
}

/// The first piece, and what's needed to go on from there.
pub struct Begun {
    /// Where the structure is, for its biome and its condition.
    pub at: At,
    piece: Piece,
    size: i32,
    aliases: HashMap<String, String>,
}

/// The part before the biome is looked at. `at` has the height that was drawn for the structure.
pub fn begin(
    config: &Config,
    pools: &Pools,
    tools: Tools,
    site: &mut dyn Site,
    seed: i64,
    at: At,
    dice: &mut dyn Dice,
) -> Option<Begun> {
    let size = config.size.sample(dice);
    let aliases = aliases(&config.aliases, at, seed, tools.warn);
    let turn = if config.fixed_rotation { Turn::None } else { Turn::ALL[dice.below(4) as usize] };
    let pool = match &config.start {
        Value::String(name) => {
            let name = full(name);
            pools.get(tools, aliases.get(&name).unwrap_or(&name)).or_else(|| pools.get(tools, &name))
        }
        inside => {
            let read = || Pool::read(tools, inside).map(Arc::new).ok();
            config.pool.get_or_init(read).clone()
        }
    }?;
    let element = pool.one(dice).filter(|element| !element.is_empty())?;
    let anchor = match &config.first_jigsaw {
        Some(name) => match element.jigsaws(at, turn, dice).iter().find(|jigsaw| *jigsaw.name == **name) {
            Some(jigsaw) => jigsaw.at,
            None => {
                (tools.warn)(format!("No starting jigsaw {name} found in start pool {}", config.start));
                return None;
            }
        },
        None => at,
    };
    let off: At = std::array::from_fn(|n| anchor[n] - at[n]);
    let place: At = std::array::from_fn(|n| at[n] - off[n]);
    let mut area = element.area(place, turn);
    let (x, z) = ((area.high[0] + area.low[0]) / 2, (area.high[2] + area.low[2]) / 2);
    let y = match config.begin {
        Start::AsDrawn => place[1],
        Start::OnTop(top) => at[1] + site.first_free(top, x, z),
        Start::Snap(step) => snap(site, step, [x, place[1], z])?,
    };
    let ground = 1;
    let lift = y - (area.low[1] + ground);
    area.lift(lift);
    if config.padding != [0; 2]
        && (area.low[1] < site.bottom() + config.padding[0] || area.high[1] > site.top() - config.padding[1])
    {
        return None;
    }
    let piece = Piece { element, at: [place[0], place[1] + lift, place[2]], turn, area, ground, junctions: Vec::new() };
    Some(Begun { at: [x, y + off[1], z], piece, size, aliases })
}

/// `SurfaceSnap.findY`.
fn snap(site: &mut dyn Site, step: i32, [x, mut y, z]: At) -> Option<i32> {
    let column = site.solid(x, z);
    let (bottom, top) = (site.bottom(), site.top());
    let mut before = true;
    while (bottom..=top).contains(&y) {
        y += step;
        let now = usize::try_from(y - bottom).ok().and_then(|n| column.get(n)).copied().unwrap_or(false);
        if !before && now {
            return Some(y);
        }
        before = now;
    }
    None
}

/// Room for pieces: a box, and what's taken in it.
struct Room {
    whole: Area,
    taken: Vec<Area>,
}

impl Room {
    fn fits(&self, area: &Area) -> bool {
        area.inside(&self.whole) && !self.taken.iter().any(|other| other.touches(area))
    }
}

/// A piece whose jigsaw blocks still have to get their turn.
struct Waiting {
    piece: usize,
    room: usize,
    depth: i32,
}

/// Which pieces are the same for how often they may come.
#[derive(PartialEq, Eq, Hash)]
enum Group {
    Named(String),
    /// Those that one modifier put in several pools are the same piece in the original.
    Added(String),
    Only(usize),
}

struct Layout<'a, 'b> {
    config: &'a Config,
    pools: &'a Pools,
    tools: Tools<'a>,
    site: &'b mut dyn Site,
    dice: &'b mut dyn Dice,
    size: i32,
    aliases: HashMap<String, String>,
    pieces: Vec<Piece>,
    rooms: Vec<Room>,
    counts: HashMap<Group, i32>,
    /// The most important first, and among those the oldest.
    waiting: BTreeMap<i32, VecDeque<Waiting>>,
}

/// The part after it: everything that hangs on the first piece.
pub fn go_on(
    config: &Config,
    pools: &Pools,
    tools: Tools,
    site: &mut dyn Site,
    begun: Begun,
    dice: &mut dyn Dice,
) -> Vec<Piece> {
    let Begun { at: [x, y, z], piece, size, aliases } = begun;
    if size <= 0 {
        return vec![piece];
    }
    let whole = Area {
        low: [x - config.across, (y - config.vertical).max(site.bottom() + config.padding[0]), z - config.across],
        // The original leaves out the topmost layer of the world, which the game itself does use.
        high: [
            x + config.across,
            (y + config.vertical + 1).min(site.top() - config.padding[1]) - 1,
            z + config.across,
        ],
    };
    let taken = if piece.element.may_be_overlapped() { Vec::new() } else { vec![piece.area] };
    let mut layout = Layout {
        config,
        pools,
        tools,
        site,
        dice,
        size,
        aliases,
        pieces: vec![piece],
        rooms: vec![Room { whole, taken }],
        counts: HashMap::new(),
        waiting: BTreeMap::new(),
    };
    let mut next = Some(Waiting { piece: 0, room: 0, depth: 0 });
    while let Some(waiting) = next {
        layout.children(&waiting);
        next = layout.next();
    }
    layout.pieces
}

impl Layout<'_, '_> {
    fn next(&mut self) -> Option<Waiting> {
        let mut first = self.waiting.last_entry()?;
        let next = first.get_mut().pop_front();
        if first.get().is_empty() {
            first.remove();
        }
        next
    }

    fn pool(&self, name: &str) -> Option<Arc<Pool>> {
        self.pools.get(self.tools, self.aliases.get(name).map_or(name, String::as_str))
    }

    /// Joins something to each jigsaw block of a piece where that goes.
    fn children(&mut self, parent: &Waiting) {
        let piece = &self.pieces[parent.piece];
        let (element, area) = (piece.element.clone(), piece.area);
        let mut inside = None;
        for jigsaw in element.jigsaws(piece.at, piece.turn, self.dice) {
            let ahead = jigsaw.ahead();
            let name = self.aliases.get(&*jigsaw.pool).map_or(&*jigsaw.pool, String::as_str).to_owned();
            let Some(pool) = self.pools.get(self.tools, &name) else {
                (self.tools.warn)(format!("Couldn't find template pool reference: {name} (Jigsaw block location: {ahead:?})"));
                continue;
            };
            if pool.total == 0 {
                if name != NO_POOL {
                    (self.tools.warn)(format!("Referenced template pool is empty: {name} (Jigsaw block location: {ahead:?})"));
                }
                continue;
            }
            let room = if area.holds(ahead) && !element.may_be_overlapped() {
                *inside.get_or_insert_with(|| {
                    self.rooms.push(Room { whole: area, taken: Vec::new() });
                    self.rooms.len() - 1
                })
            } else {
                parent.room
            };
            let mut held = Held::Named(name);
            let mut asked: Vec<String> = Vec::new();
            let mut first = true;
            loop {
                let candidates = self.candidates(&held, &mut asked, parent.depth, first);
                if candidates.is_empty() || self.child(&candidates, parent, &jigsaw, room) {
                    break;
                }
                let Held::Named(name) = &held else { break };
                let Some(pool) = self.pools.get(self.tools, name) else { break };
                held = pool.fallback.clone();
                first = false;
            }
        }
    }

    /// `getPoolElements`: the pieces to try, in order.
    fn candidates(&mut self, held: &Held, asked: &mut Vec<String>, depth: i32, first: bool) -> Vec<Arc<Element>> {
        // One without a name counts as the empty one.
        let Held::Named(name) = held else { return Vec::new() };
        if name == NO_POOL {
            return Vec::new();
        }
        let fallback = |layout: &Self, pool: &Pool| match &pool.fallback {
            Held::Named(name) => layout.pools.get(layout.tools, name),
            Held::Inside(pool) => Some(pool.clone()),
        };
        if self.config.breaks_parity || !self.config.vanilla {
            if asked.contains(name) {
                return Vec::new();
            }
            asked.push(name.clone());
            let mut pool = self.pools.get(self.tools, name);
            if depth == self.size && first {
                pool = pool.and_then(|pool| fallback(self, &pool));
            }
            return pool.map(|pool| pool.by_weight(self.dice)).unwrap_or_default();
        }
        if !first {
            return Vec::new();
        }
        let Some(pool) = self.pools.get(self.tools, name) else { return Vec::new() };
        let mut all = if depth == self.size { Vec::new() } else { pool.shuffled(self.dice) };
        if let Some(fallback) = fallback(self, &pool) {
            all.extend(fallback.shuffled(self.dice));
        }
        all
    }

    /// `findValidChildPiece`: joins the first one that fits. True also when it's meant to stay empty.
    fn child(&mut self, candidates: &[Arc<Element>], parent: &Waiting, jigsaw: &Jigsaw, room: usize) -> bool {
        let ahead = jigsaw.ahead();
        let piece = &self.pieces[parent.piece];
        let (floor, parent_rigid, parent_ground) = (piece.area.low[1], piece.element.rigid, piece.ground);
        let above_floor = jigsaw.at[1] - floor;
        // The ground at the jigsaw block. Whichever piece asks first says how it's measured.
        let mut surface: Option<i32> = None;
        for element in candidates {
            if element.is_empty() {
                return true;
            }
            let group = element.extra.as_ref().map(|extra| match (&extra.name, &extra.added) {
                (Some(name), _) => Group::Named(name.clone()),
                (None, Some(added)) => Group::Added(added.clone()),
                (None, None) => Group::Only(Arc::as_ptr(element) as usize),
            });
            if let (Some(extra), Some(group)) = (&element.extra, &group) {
                let count = self.counts.get(group).copied().unwrap_or(0);
                let fine = extra.depth.is_none_or(|(least, most)| (least..=most).contains(&parent.depth))
                    && extra.forced.is_none_or(|forced| count < forced)
                    && extra.most.is_none_or(|most| count < most)
                    && extra.condition.as_ref().is_none_or(|condition| condition.test(self.site.plan(), ahead));
                if !fine {
                    continue;
                }
            }
            let top = element.extra.as_ref().map_or(Top::WorldSurfaceWg, |extra| extra.top);
            let mut turns = Turn::ALL;
            shuffle(&mut turns, self.dice);
            for turn in turns {
                let jigsaws = element.jigsaws([0; 3], turn, self.dice);
                let plain = element.area([0; 3], turn);
                let higher = if self.config.expansion_hack && plain.tall() <= 16 { self.higher(&jigsaws, &plain) } else { 0 };
                for other in jigsaws.iter().filter(|other| jigsaw.takes(other)) {
                    let mut at: At = std::array::from_fn(|n| ahead[n] - other.at[n]);
                    let mut area = element.area(at, turn);
                    let drop = above_floor - other.at[1] + jigsaw.front.step()[1];
                    let mut ground = |site: &mut dyn Site| {
                        *surface.get_or_insert_with(|| site.first_free(top, jigsaw.at[0], jigsaw.at[2]))
                    };
                    let y = if parent_rigid && element.rigid { floor + drop } else { ground(self.site) - other.at[1] };
                    let lift = y - area.low[1];
                    area.lift(lift);
                    at[1] += lift;
                    if higher > 0 {
                        let tall = (higher + 1).max(area.high[1] - area.low[1]);
                        area.high[1] = area.high[1].max(area.low[1] + tall);
                    }
                    let extra = element.extra.as_ref();
                    if !extra.is_some_and(|extra| extra.may_overlap) && !self.rooms[room].fits(&area) {
                        continue;
                    }
                    if let Some(group) = group {
                        *self.counts.entry(group).or_default() += 1;
                    }
                    if !element.may_be_overlapped() {
                        self.rooms[room].taken.push(area);
                    }
                    let own_ground = if element.rigid { parent_ground - drop } else { 1 };
                    let joined = if parent_rigid {
                        floor + above_floor
                    } else if element.rigid {
                        y + other.at[1]
                    } else {
                        ground(self.site) + drop / 2
                    };
                    self.pieces[parent.piece].junctions.push(Junction {
                        x: ahead[0],
                        ground: joined - above_floor + parent_ground,
                        z: ahead[2],
                        drop,
                        rigid: element.rigid,
                    });
                    let junction = Junction {
                        x: jigsaw.at[0],
                        ground: joined - other.at[1] + own_ground,
                        z: jigsaw.at[2],
                        drop: -drop,
                        rigid: parent_rigid,
                    };
                    let element = element.clone();
                    self.pieces.push(Piece { element, at, turn, area, ground: own_ground, junctions: vec![junction] });
                    if parent.depth < self.size {
                        let waiting = Waiting { piece: self.pieces.len() - 1, room, depth: parent.depth + 1 };
                        self.waiting.entry(jigsaw.placement_priority).or_default().push_back(waiting);
                    }
                    return true;
                }
            }
        }
        false
    }

    /// How tall a piece could get by what still comes on top of it.
    fn higher(&self, jigsaws: &[Jigsaw], area: &Area) -> i32 {
        let inside = jigsaws.iter().filter(|jigsaw| area.holds(jigsaw.ahead()));
        let tallest = inside.filter_map(|jigsaw| {
            let pool = self.pool(&jigsaw.pool)?;
            let fallback = match &pool.fallback {
                Held::Named(name) => self.pools.get(self.tools, name),
                Held::Inside(pool) => Some(pool.clone()),
            };
            Some(pool.tallest().max(fallback.map_or(0, |pool| pool.tallest())))
        });
        tallest.max().unwrap_or(0)
    }
}
