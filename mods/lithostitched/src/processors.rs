//! What changes the blocks of a building while it's put down: this mod's own changers, and the game's, because one can
//! stand inside the other.
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

use serde_json::Value;

use crate::java_order::identifier_hash;
use crate::json::{Read, array, bool_or_else, field, float, float_or, full, id, int, int_or, ours, text, weighted};
use crate::land::{At, Blocks, Dice, Ints, Maker, Provider, Top};
use crate::placement::Ground;
use crate::predicates::Asked;
use crate::random::Legacy;
use crate::world::World;

/// The folder their lists are in.
const LISTS: &str = "worldgen/processor_list";

/// A block of a building on its way into the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub at: At,
    pub state: u32,
    pub data: Option<Data>,
}

/// What a block has in it. The game's side knows the words themselves; here is only what happens to them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// Whether it starts from what the building's file says.
    pub from_file: bool,
    pub edits: Vec<Edit>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Loot(String, i64),
    /// `CompoundTag.merge`.
    Add(Arc<Value>),
}

/// A block as it is in the building's file.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub at: At,
    pub state: u32,
    pub has_data: bool,
    /// What a jigsaw block turns into; `Some(None)` for nothing at all.
    pub becomes: Option<Option<u32>>,
}

/// Where the building goes.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    /// Its corner.
    pub at: At,
    /// The place the structure turns around, which stands for the structure's start.
    pub pivot: At,
    pub seed: i64,
}

/// What the changers can ask while a building is put down.
pub struct Run<'a> {
    pub ground: &'a mut dyn Ground,
    pub site: Site,
    /// Whether a block fills all of its place.
    pub full: &'a dyn Fn(u32) -> bool,
    /// `StructurePlaceSettings.random`: dice for all blocks together. Without them each block has its own.
    shared: Option<&'a mut dyn Dice>,
    biomes: HashMap<At, String>,
}

impl<'a> Run<'a> {
    pub fn new(ground: &'a mut dyn Ground, site: Site, full: &'a dyn Fn(u32) -> bool) -> Self {
        Self { ground, site, full, shared: None, biomes: HashMap::new() }
    }
    pub fn with_dice(mut self, dice: Option<&'a mut dyn Dice>) -> Self {
        self.shared = dice;
        self
    }
    fn blocks(&mut self) -> &dyn Blocks {
        self.ground.land().blocks()
    }
    fn there(&mut self, at: At) -> u32 {
        self.ground.land().state(at)
    }
    /// The biome that the world's numbers give, without the rough edges between biomes.
    fn biome(&mut self, at: At) -> &str {
        let ground = &mut self.ground;
        self.biomes.entry(at.map(|part| part >> 2)).or_insert_with(|| ground.plan().biome(at))
    }
}

pub type List = Vec<Processor>;

/// How the game writes a block's state: a name, or a name with properties.
pub struct State {
    block: String,
    properties: Vec<(String, String)>,
    known: OnceLock<u32>,
}

impl State {
    fn read(value: &Value) -> Read<Self> {
        let (block, properties) = match value {
            Value::String(name) => (full(name), None),
            _ => match value.get("id").or_else(|| value.get("Name")).and_then(Value::as_str) {
                Some(name) => (full(name), value.get("properties").or_else(|| value.get("Properties"))),
                None => return Err(format!("Not a block state: {value}")),
            },
        };
        let word = |value: &Value| value.as_str().map_or_else(|| value.to_string(), str::to_owned);
        let properties = properties.and_then(Value::as_object).into_iter().flatten();
        Ok(Self { block, properties: properties.map(|(name, value)| (name.clone(), word(value))).collect(), known: OnceLock::new() })
    }
    fn number(&self, blocks: &dyn Blocks) -> u32 {
        *self.known.get_or_init(|| {
            let usual = blocks.usual(&self.block);
            self.properties.iter().fold(usual, |state, (name, value)| blocks.with(state, name, value))
        })
    }
}

pub enum Is {
    Anything,
    Block(String),
    State(State),
    Tagged(String),
    SometimesBlock(String, f32),
    SometimesState(State, f32),
    Between(i32, i32),
    Not(Box<Is>),
    All(Vec<Is>),
    Any(Vec<Is>),
}

impl Is {
    fn read(value: &Value) -> Read<Self> {
        let chance = || Ok::<_, String>(float(field(value, "probability")?)? as f32);
        let state = || State::read(field(value, "block_state")?);
        let rules = || array(value, "rules")?.iter().map(Self::read).collect::<Read<Vec<_>>>();
        Ok(match full(text(value, "predicate_type")?).as_str() {
            "minecraft:always_true" => Self::Anything,
            "minecraft:block_match" => Self::Block(id(value, "block")?),
            "minecraft:blockstate_match" => Self::State(state()?),
            "minecraft:tag_match" => Self::Tagged(id(value, "tag")?),
            "minecraft:random_block_match" => Self::SometimesBlock(id(value, "block")?, chance()?),
            "minecraft:random_blockstate_match" => Self::SometimesState(state()?, chance()?),
            "minecraft:height_match" => {
                Self::Between(int(field(value, "min_inclusive")?)?, int(field(value, "max_inclusive")?)?)
            }
            "minecraft:not" => Self::Not(Box::new(Self::read(field(value, "rule")?)?)),
            "minecraft:all_of" => Self::All(rules()?),
            "minecraft:any_of" => Self::Any(rules()?),
            other => return Err(format!("Unknown rule test {other}")),
        })
    }
    fn test(&self, blocks: &dyn Blocks, state: u32, at: At, dice: &mut Legacy) -> bool {
        match self {
            Self::Anything => true,
            Self::Block(name) => blocks.name(state) == name,
            Self::State(wanted) => wanted.number(blocks) == state,
            Self::Tagged(tag) => blocks.tagged(state, tag),
            Self::SometimesBlock(name, chance) => blocks.name(state) == name && dice.float() < *chance,
            Self::SometimesState(wanted, chance) => wanted.number(blocks) == state && dice.float() < *chance,
            Self::Between(least, most) => (*least..=*most).contains(&at[1]),
            Self::Not(rule) => !rule.test(blocks, state, at, dice),
            Self::All(rules) => rules.iter().all(|rule| rule.test(blocks, state, at, dice)),
            Self::Any(rules) => rules.iter().any(|rule| rule.test(blocks, state, at, dice)),
        }
    }
}

/// `PosRuleTest`: how likely it is, by how far away it is.
pub enum Far {
    Always,
    Chance { chances: [f32; 2], distances: [i32; 2], axis: Option<usize> },
}

impl Far {
    fn read(value: Option<&Value>) -> Read<Self> {
        let Some(value) = value else { return Ok(Self::Always) };
        let axis = match full(text(value, "predicate_type")?).as_str() {
            "minecraft:always_true" => return Ok(Self::Always),
            "minecraft:linear_pos" => None,
            "minecraft:axis_aligned_linear_pos" => Some(match value.get("axis").and_then(Value::as_str) {
                Some("x") => 0,
                None | Some("y") => 1,
                Some("z") => 2,
                Some(other) => return Err(format!("axis: {other}")),
            }),
            other => return Err(format!("Unknown position test {other}")),
        };
        let distances = [int_or(value, "min_dist", 0)?, int_or(value, "max_dist", 0)?];
        if distances[0] >= distances[1] {
            return Err(format!("Invalid range: [{},{}]", distances[0], distances[1]));
        }
        let chances = [float_or(value, "min_chance", 0.0)? as f32, float_or(value, "max_chance", 0.0)? as f32];
        Ok(Self::Chance { chances, distances, axis })
    }
    fn test(&self, at: At, from: At, dice: &mut dyn Dice) -> bool {
        let Self::Chance { chances: [low, high], distances: [near, far], axis } = self else { return true };
        let distance = match axis {
            None => (0..3).map(|n| (at[n] - from[n]).abs()).sum::<i32>(),
            Some(axis) => ((at[*axis] - from[*axis]) as f32).abs() as i32,
        };
        let drawn = dice.float();
        let part = (distance - near) as f32 / (far - near) as f32;
        let chance = if part < 0.0 { *low } else if part > 1.0 { *high } else { low + part * (high - low) };
        drawn <= chance
    }
}

/// What happens to what's in a block.
pub enum Change {
    Nothing,
    Clear,
    Loot(String),
    Add(Arc<Value>),
    All(Vec<Change>),
    One(Vec<(Change, i32)>),
}

impl Change {
    fn read(value: Option<&Value>) -> Read<Self> {
        let Some(value) = value else { return Ok(Self::Nothing) };
        let kind = text(value, "type")?;
        if let Some(kind) = ours(kind) {
            return Ok(match kind {
                "apply_all" => {
                    Self::All(array(value, "modifiers")?.iter().map(|one| Self::read(Some(one))).collect::<Read<_>>()?)
                }
                "apply_random" => {
                    let all = weighted(field(value, "modifiers")?)?;
                    let read = |(one, weight): (Value, i32)| Ok((Self::read(Some(&one))?, weight));
                    Self::One(all.into_iter().map(read).collect::<Read<_>>()?)
                }
                other => return Err(format!("Unknown block entity modifier lithostitched:{other}")),
            });
        }
        Ok(match full(kind).as_str() {
            "minecraft:passthrough" => Self::Nothing,
            "minecraft:clear" => Self::Clear,
            "minecraft:append_loot" => Self::Loot(id(value, "loot_table")?),
            "minecraft:append_static" => Self::Add(Arc::new(field(value, "data")?.clone())),
            other => return Err(format!("Unknown block entity modifier {other}")),
        })
    }
    fn apply(&self, data: Option<Data>, dice: &mut Legacy) -> Option<Data> {
        let edited = |edit: Edit| {
            let mut data = data.clone().unwrap_or_default();
            data.edits.push(edit);
            Some(data)
        };
        match self {
            Self::Nothing => data,
            Self::Clear => Some(Data::default()),
            Self::Loot(table) => {
                let seed = dice.long();
                edited(Edit::Loot(table.clone(), seed))
            }
            Self::Add(more) => edited(Edit::Add(more.clone())),
            Self::All(all) => all.iter().fold(data, |data, one| one.apply(data, dice)),
            Self::One(all) => match pick(all, dice) {
                Some(one) => one.apply(data, dice),
                None => data,
            },
        }
    }
}

/// `WeightedList.getRandom`.
fn pick<'a, T>(all: &'a [(T, i32)], dice: &mut dyn Dice) -> Option<&'a T> {
    let total: i32 = all.iter().map(|(_, weight)| weight).sum();
    if total <= 0 {
        return None;
    }
    let mut left = dice.below(total);
    all.iter()
        .find(|(_, weight)| {
            left -= weight;
            left < 0
        })
        .map(|(one, _)| one)
}

/// The place that something goes by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    Block,
    Piece,
    Structure,
}

impl By {
    fn mode(name: &str) -> Read<Self> {
        match name {
            "per_block" => Ok(Self::Block),
            "per_piece" => Ok(Self::Piece),
            "per_structure" => Ok(Self::Structure),
            other => Err(format!("Unknown random mode {other}")),
        }
    }
    fn position(name: &str) -> Read<Self> {
        match name {
            "block" => Ok(Self::Block),
            "piece" => Ok(Self::Piece),
            "structure_start" => Ok(Self::Structure),
            other => Err(format!("Unknown position {other}")),
        }
    }
    fn place(self, site: &Site, block: At) -> At {
        match self {
            Self::Block => block,
            Self::Piece => site.at,
            Self::Structure => site.pivot,
        }
    }
}

/// `RandomSettings`.
#[derive(Clone, Copy, Debug)]
pub struct Draw {
    by: By,
    name: i32,
}

impl Draw {
    fn read(value: Option<&Value>) -> Read<Self> {
        let usual = "lithostitched:default".to_owned();
        let (by, name) = match value {
            None => (By::Block, usual),
            Some(Value::String(mode)) => (By::mode(mode)?, usual),
            Some(value) => {
                let mode = value.get("mode").and_then(Value::as_str).and_then(|mode| By::mode(mode).ok());
                (mode.unwrap_or(By::Block), id(value, "name")?)
            }
        };
        Ok(Self { by, name: identifier_hash(&name) })
    }
    fn dice(self, site: &Site, block: At) -> Legacy {
        Legacy::at_place(site.seed.wrapping_add(i64::from(self.name)), self.by.place(site, block))
    }
}

pub enum When {
    True,
    All(Vec<When>),
    Any(Vec<When>),
    Not(Box<When>),
    Chance(f32),
    Blocks { blocks: Arc<Vec<String>>, properties: Vec<(String, Asked)>, there: bool },
    Biomes(Arc<BTreeSet<String>>, By),
    Far(Far, By),
}

impl When {
    fn read(maker: &dyn Maker, value: &Value) -> Read<Self> {
        let all = |list: &Vec<Value>| list.iter().map(|one| Self::read(maker, one)).collect::<Read<Vec<_>>>();
        if let Value::Array(list) = value {
            return Ok(Self::All(all(list)?));
        }
        let kind = text(value, "type")?;
        Ok(match ours(kind) {
            Some("true") => Self::True,
            Some("all_of") => Self::All(all(array(value, "conditions")?)?),
            Some("any_of") => Self::Any(all(array(value, "conditions")?)?),
            Some("not") => Self::Not(Box::new(Self::read(maker, field(value, "condition")?)?)),
            Some("random_chance") => match float(field(value, "chance")?)? as f32 {
                chance if (0.0..=1.0).contains(&chance) => Self::Chance(chance),
                chance => return Err(format!("chance: Value {chance} outside of range [0.0:1.0]")),
            },
            Some("matching_blocks") => {
                // One that can't be read counts as none.
                let read = |(name, asked): (&String, &Value)| Ok((name.clone(), Asked::read(asked)?));
                let properties = value.get("properties").and_then(Value::as_object);
                let properties = properties.map(|all| all.iter().map(read).collect::<Read<Vec<_>>>());
                Self::Blocks {
                    blocks: maker.blocks(field(value, "blocks")?)?,
                    properties: properties.and_then(Result::ok).unwrap_or_default(),
                    there: value.get("match_type").and_then(Value::as_str) == Some("location"),
                }
            }
            Some("matching_biomes") => {
                Self::Biomes(maker.biomes(field(value, "biomes")?)?, By::position(text(value, "position")?)?)
            }
            Some("position") => {
                let piece = value.get("anchor").and_then(Value::as_str) == Some("piece");
                Self::Far(Far::read(Some(field(value, "predicate")?))?, if piece { By::Piece } else { By::Structure })
            }
            _ => return Err(format!("Unknown processor condition {kind}")),
        })
    }
    /// `inside` is where the block is in the building's file.
    fn test(&self, run: &mut Run, block: &Block, inside: At, dice: &mut Legacy) -> bool {
        match self {
            Self::True => true,
            Self::All(all) => all.iter().all(|one| one.test(run, block, inside, dice)),
            Self::Any(all) => all.iter().any(|one| one.test(run, block, inside, dice)),
            Self::Not(one) => !one.test(run, block, inside, dice),
            Self::Chance(chance) => dice.float() < *chance,
            Self::Blocks { blocks: wanted, properties, there } => {
                let state = if *there { run.there(block.at) } else { block.state };
                let blocks = run.blocks();
                wanted.iter().any(|name| name == blocks.name(state))
                    && properties.iter().all(|(name, asked)| blocks.property(state, name).is_some_and(|value| asked.fits(value)))
            }
            Self::Biomes(biomes, by) => {
                let at = by.place(&run.site, block.at);
                biomes.contains(run.biome(at))
            }
            Self::Far(far, by) => {
                let from = match by {
                    By::Structure => run.site.pivot,
                    _ => std::array::from_fn(|n| block.at[n] - inside[n]),
                };
                far.test(block.at, from, dice)
            }
        }
    }
}

pub struct Rule {
    input: Is,
    location: Is,
    position: Far,
    output: State,
    change: Change,
}

pub enum Processor {
    Nothing,
    Tick,
    Ignore(Vec<String>),
    Rot(Option<Arc<Vec<String>>>, f32),
    Gravity(Top, i32),
    Rules(Vec<Rule>),
    Protected(Arc<Vec<String>>),
    Capped(Box<Processor>, Arc<dyn Ints>),
    Jigsaws,
    Age(f32),
    Lava,
    Blackstone,
    Several(List),
    Random(Vec<(List, i32)>, Draw),
    When(Draw, When, List, List),
    Set { provider: Arc<dyn Provider>, keep: bool, by: By, change: Change },
    Swap(HashMap<String, String>),
    Discard,
}

/// Reads them. A list can name others.
pub struct Reader<'a> {
    pub maker: &'a dyn Maker,
    pub world: &'a World,
}

impl Reader<'_> {
    /// A list, or the name of one.
    pub fn list(&self, value: &Value) -> Read<List> {
        self.list_at(value, 0)
    }

    fn list_at(&self, value: &Value, depth: u32) -> Read<List> {
        if depth > 32 {
            return Err("A processor list has itself in it".into());
        }
        let all = match value {
            Value::String(name) => {
                let name = full(name);
                let registry = self.world.registries.get("processor_lists");
                let inside = registry.and_then(|all| all.read_only(&name)).ok_or_else(|| format!("Unknown processor list {name}"))?;
                return self.list_at(&inside, depth + 1);
            }
            Value::Array(all) => all,
            _ => array(value, "processors")?,
        };
        all.iter().map(|one| self.processor(one, depth)).collect()
    }

    /// The lists that a set of them stands for.
    fn lists(&self, value: &Value, depth: u32) -> Read<Vec<List>> {
        match value {
            Value::String(name) if name.starts_with('#') => {
                let names = self.world.holders(LISTS, value)?;
                names.into_iter().map(|name| self.list_at(&Value::String(name), depth)).collect()
            }
            Value::Array(all) if !all.iter().any(|one| one.get("processor_type").is_some()) => {
                all.iter().map(|one| self.list_at(one, depth)).collect()
            }
            one => Ok(vec![self.list_at(one, depth)?]),
        }
    }

    fn processor(&self, value: &Value, depth: u32) -> Read<Processor> {
        let maker = self.maker;
        // One can stand there without its braces.
        let few = |value: &Value| match value {
            Value::Array(all) => all.iter().map(|one| self.processor(one, depth)).collect(),
            one => Ok(vec![self.processor(one, depth)?]),
        };
        let kind = text(value, "processor_type")?;
        if let Some(kind) = ours(kind) {
            return Ok(match kind {
                "reference" => {
                    Processor::Several(self.lists(field(value, "processor_lists")?, depth)?.into_iter().flatten().collect())
                }
                // A list that isn't there does nothing.
                "internal/unbound_reference" => {
                    let name = id(value, "name")?;
                    let known = self.world.registries.get("processor_lists").is_some_and(|all| all.read_only(&name).is_some());
                    Processor::Several(if known { self.list_at(&Value::String(name), depth)? } else { Vec::new() })
                }
                "apply_random" => {
                    let lists = field(value, "processor_lists")?;
                    let by_weight = lists.as_array().is_some_and(|all| !all.is_empty() && all.iter().all(|one| one.get("data").is_some()));
                    let lists = if by_weight {
                        let read = |(one, weight): (Value, i32)| Ok((self.list_at(&one, depth)?, weight));
                        weighted(lists)?.into_iter().map(read).collect::<Read<_>>()?
                    } else {
                        self.lists(lists, depth)?.into_iter().map(|list| (list, 1)).collect()
                    };
                    Processor::Random(lists, Draw::read(Some(field(value, "mode")?))?)
                }
                "condition" => Processor::When(
                    Draw::read(value.get("random_mode")).or_else(|_| Draw::read(None))?,
                    When::read(maker, field(value, "if_true")?)?,
                    few(field(value, "then")?)?,
                    value.get("else").map_or(Ok(Vec::new()), few).unwrap_or_default(),
                ),
                "set_block" => Processor::Set {
                    provider: maker.provider(field(value, "state_provider")?)?,
                    keep: bool_or_else(value, "preserve_state", true),
                    by: value.get("random_mode").and_then(Value::as_str).and_then(|name| By::mode(name).ok()).unwrap_or(By::Block),
                    change: Change::read(value.get("block_entity_modifier")).unwrap_or(Change::Nothing),
                },
                "block_swap" => {
                    let swaps = field(value, "blocks")?.as_object().ok_or("blocks: not a map")?;
                    let swaps = swaps.iter().filter_map(|(from, to)| Some((full(from), full(to.as_str()?))));
                    Processor::Swap(swaps.filter(|(_, to)| maker.is_block(to)).collect())
                }
                "discard_input" => Processor::Discard,
                "schedule_tick" => Processor::Tick,
                other => return Err(format!("Unknown processor lithostitched:{other}")),
            });
        }
        Ok(match full(kind).as_str() {
            "minecraft:nop" => Processor::Nothing,
            "minecraft:block_ignore" => {
                let blocks = array(value, "blocks")?.iter().map(|one| Ok(State::read(one)?.block));
                Processor::Ignore(blocks.collect::<Read<_>>()?)
            }
            "minecraft:block_rot" => Processor::Rot(
                value.get("rottable_blocks").map(|blocks| maker.blocks(blocks)).transpose()?,
                float(field(value, "integrity")?)? as f32,
            ),
            "minecraft:gravity" => {
                let top = value.get("heightmap").and_then(Value::as_str).map_or(Ok(Top::WorldSurfaceWg), Top::read)?;
                Processor::Gravity(top, int_or(value, "offset", 0)?)
            }
            "minecraft:protected_blocks" => Processor::Protected(maker.blocks(field(value, "value")?)?),
            "minecraft:jigsaw_replacement" => Processor::Jigsaws,
            "minecraft:block_age" => Processor::Age(float(field(value, "mossiness")?)? as f32),
            "minecraft:lava_submerged_block" => Processor::Lava,
            "minecraft:blackstone_replace" => Processor::Blackstone,
            "minecraft:capped" => {
                let limit = maker.ints(field(value, "limit")?)?;
                if limit.least() < 1 {
                    return Err("limit: has to be at least 1".into());
                }
                Processor::Capped(Box::new(self.processor(field(value, "delegate")?, depth)?), limit)
            }
            "minecraft:rule" => {
                let rule = |one: &Value| {
                    Ok(Rule {
                        input: Is::read(field(one, "input_predicate")?)?,
                        location: Is::read(field(one, "location_predicate")?)?,
                        position: Far::read(one.get("position_predicate"))?,
                        output: State::read(field(one, "output_state")?)?,
                        change: Change::read(one.get("block_entity_modifier"))?,
                    })
                };
                Processor::Rules(array(value, "rules")?.iter().map(rule).collect::<Read<_>>()?)
            }
            other => return Err(format!("Unknown processor {other}")),
        })
    }
}

/// All of a list on one block. `None` when one of them takes the block away.
fn all(list: &[Processor], run: &mut Run, mut block: Block, drawn: &Drawn) -> Option<Block> {
    for one in list {
        block = one.process(run, block, drawn)?;
    }
    Some(block)
}

impl Processor {
    fn process(&self, run: &mut Run, block: Block, drawn: &Drawn) -> Option<Block> {
        let at = block.at;
        Some(match self {
            // What `Capped` does comes after all blocks.
            Self::Nothing | Self::Capped(..) => block,
            Self::Tick => {
                run.ground.land().tick(at, block.state);
                block
            }
            Self::Discard => return None,
            Self::Ignore(names) => {
                let name = run.blocks().name(block.state);
                return (!names.iter().any(|other| other == name)).then_some(block);
            }
            Self::Rot(which, whole) => {
                let name = run.blocks().name(block.state);
                let rots = which.as_ref().is_none_or(|which| which.iter().any(|other| other == name));
                let mut draw = || match &mut run.shared {
                    Some(dice) => dice.float(),
                    None => Legacy::for_place(at).float(),
                };
                return (!rots || draw() <= *whole).then_some(block);
            }
            Self::Gravity(top, offset) => {
                let height = run.ground.land().height(*top, at[0], at[2]) + offset;
                Block { at: [at[0], height + drawn.at[1], at[2]], ..block }
            }
            Self::Protected(names) => {
                let there = run.there(at);
                let name = run.blocks().name(there);
                return (!names.iter().any(|other| other == name)).then_some(block);
            }
            Self::Jigsaws => match drawn.becomes {
                Some(state) if block.data.is_some() && run.blocks().name(block.state) == "minecraft:jigsaw" => {
                    Block { at, state: state?, data: None }
                }
                _ => block,
            },
            Self::Lava => {
                let there = run.there(at);
                if run.blocks().name(there) == "minecraft:lava" && !(run.full)(block.state) {
                    Block { state: run.blocks().usual("minecraft:lava"), ..block }
                } else {
                    block
                }
            }
            Self::Age(mossiness) => {
                let blocks = run.ground.land().blocks();
                let state = match &mut run.shared {
                    Some(dice) => age(blocks, *mossiness, block.state, &mut **dice),
                    None => age(blocks, *mossiness, block.state, &mut Legacy::for_place(at)),
                };
                Block { state, ..block }
            }
            Self::Blackstone => {
                let blocks = run.blocks();
                let Some(new) = blackstone(blocks.name(block.state)) else { return Some(block) };
                let keep = ["facing", "half", "type"].into_iter().filter_map(|name| Some((name, blocks.property(block.state, name)?)));
                let state = keep.fold(blocks.usual(new), |state, (name, value)| blocks.with(state, name, value));
                Block { state, ..block }
            }
            Self::Rules(rules) => {
                let mut dice = Legacy::for_place(at);
                for rule in rules {
                    if !rule.input.test(run.blocks(), block.state, at, &mut dice) {
                        continue;
                    }
                    let there = run.there(at);
                    if rule.location.test(run.blocks(), there, at, &mut dice)
                        && rule.position.test(at, run.site.pivot, &mut dice)
                    {
                        let state = rule.output.number(run.blocks());
                        return Some(Block { at, state, data: rule.change.apply(block.data, &mut dice) });
                    }
                }
                block
            }
            Self::Several(list) => return all(list, run, block, drawn),
            Self::Random(lists, draw) => match pick(lists, &mut draw.dice(&run.site, at)) {
                Some(list) => return all(list, run, block, drawn),
                None => block,
            },
            Self::When(draw, when, then, otherwise) => {
                let mut dice = draw.dice(&run.site, at);
                let list = if when.test(run, &block, drawn.at, &mut dice) { then } else { otherwise };
                return all(list, run, block, drawn);
            }
            Self::Set { provider, keep, by, change } => {
                let place = by.place(&run.site, at);
                let mut dice = Legacy::at_place(run.site.seed, place);
                let mut state = provider.state(run.ground.land(), &mut dice, place);
                if *keep {
                    let blocks = run.blocks();
                    state = blocks.like(blocks.name(state), block.state);
                }
                Block { at, state, data: change.apply(block.data, &mut dice) }
            }
            Self::Swap(swaps) => {
                let blocks = run.blocks();
                match swaps.get(blocks.name(block.state)) {
                    Some(new) => Block { state: blocks.like(new, block.state), ..block },
                    None => block,
                }
            }
        })
    }
}

/// `BlackstoneReplaceProcessor`.
fn blackstone(name: &str) -> Option<&'static str> {
    Some(match name.strip_prefix("minecraft:")? {
        "cobblestone" | "mossy_cobblestone" => "minecraft:blackstone",
        "stone" => "minecraft:polished_blackstone",
        "stone_bricks" | "mossy_stone_bricks" => "minecraft:polished_blackstone_bricks",
        "cobblestone_stairs" | "mossy_cobblestone_stairs" => "minecraft:blackstone_stairs",
        "stone_stairs" => "minecraft:polished_blackstone_stairs",
        "stone_brick_stairs" | "mossy_stone_brick_stairs" => "minecraft:polished_blackstone_brick_stairs",
        "cobblestone_slab" | "mossy_cobblestone_slab" => "minecraft:blackstone_slab",
        "smooth_stone_slab" | "stone_slab" => "minecraft:polished_blackstone_slab",
        "stone_brick_slab" | "mossy_stone_brick_slab" => "minecraft:polished_blackstone_brick_slab",
        "stone_brick_wall" | "mossy_stone_brick_wall" => "minecraft:polished_blackstone_brick_wall",
        "cobblestone_wall" | "mossy_cobblestone_wall" => "minecraft:blackstone_wall",
        "chiseled_stone_bricks" => "minecraft:chiseled_polished_blackstone",
        "cracked_stone_bricks" => "minecraft:cracked_polished_blackstone_bricks",
        "iron_bars" => "minecraft:iron_chain",
        _ => return None,
    })
}

/// `BlockAgeProcessor`.
fn age(blocks: &dyn Blocks, mossiness: f32, state: u32, dice: &mut dyn Dice) -> u32 {
    let stairs = |dice: &mut dyn Dice, name: &str| {
        let facing = ["north", "east", "south", "west"][dice.below(4) as usize];
        let half = ["top", "bottom"][dice.below(2) as usize];
        blocks.with(blocks.with(blocks.usual(name), "facing", facing), "half", half)
    };
    let one = |dice: &mut dyn Dice, plain: [u32; 2], mossy: [u32; 2]| {
        let of = if dice.float() < mossiness { mossy } else { plain };
        of[dice.below(2) as usize]
    };
    let name = blocks.name(state);
    if ["minecraft:stone_bricks", "minecraft:stone", "minecraft:chiseled_stone_bricks"].contains(&name) {
        if dice.float() >= 0.5 {
            return state;
        }
        let plain = [blocks.usual("minecraft:cracked_stone_bricks"), stairs(dice, "minecraft:stone_brick_stairs")];
        let mossy = [blocks.usual("minecraft:mossy_stone_bricks"), stairs(dice, "minecraft:mossy_stone_brick_stairs")];
        one(dice, plain, mossy)
    } else if blocks.tagged(state, "minecraft:stairs") {
        if dice.float() >= 0.5 {
            return state;
        }
        let plain = [blocks.usual("minecraft:stone_slab"), blocks.usual("minecraft:stone_brick_slab")];
        let mossy = [blocks.like("minecraft:mossy_stone_brick_stairs", state), blocks.usual("minecraft:mossy_stone_brick_slab")];
        one(dice, plain, mossy)
    } else if blocks.tagged(state, "minecraft:slabs") {
        if dice.float() < mossiness { blocks.like("minecraft:mossy_stone_brick_slab", state) } else { state }
    } else if blocks.tagged(state, "minecraft:walls") {
        if dice.float() < mossiness { blocks.like("minecraft:mossy_stone_brick_wall", state) } else { state }
    } else if name == "minecraft:obsidian" && dice.float() < 0.15 {
        blocks.usual("minecraft:crying_obsidian")
    } else {
        state
    }
}

/// `StructureTemplate.processBlockInfos`: the blocks of a building as they go into the world. `place` says where a block
/// of its file comes; those outside `wanted` are left out. Each answer has the number of its block in `drawn`.
pub fn process(
    list: &[&Processor],
    run: &mut Run,
    drawn: &[Drawn],
    place: &dyn Fn(At) -> At,
    wanted: &dyn Fn(At) -> bool,
) -> Vec<(usize, Block)> {
    // With a limit it matters how many there are.
    let whole = list.iter().any(|one| matches!(one, Processor::Capped(..)));
    let mut placed = Vec::new();
    for (number, one) in drawn.iter().enumerate() {
        let at = place(one.at);
        if !whole && !wanted(at) {
            continue;
        }
        let data = one.has_data.then(|| Data { from_file: true, edits: Vec::new() });
        let first = Block { at, state: one.state, data };
        if let Some(block) = list.iter().try_fold(first, |block, processor| processor.process(run, block, one)) {
            placed.push((number, block));
        }
    }
    for processor in list {
        let Processor::Capped(inner, limit) = processor else { continue };
        if limit.most() == 0 || placed.is_empty() {
            continue;
        }
        let mut dice = Legacy::at_place(run.site.seed, run.site.at);
        let most = limit.sample(&mut dice).min(placed.len() as i32);
        if most < 1 {
            continue;
        }
        let mut order: Vec<usize> = (0..placed.len()).collect();
        crate::jigsaw::shuffle(&mut order, &mut dice);
        let mut changed = 0;
        for index in order {
            if changed >= most {
                break;
            }
            let (number, before) = placed[index].clone();
            if let Some(after) = inner.process(run, before.clone(), &drawn[number])
                && after != before
            {
                changed += 1;
                placed[index].1 = after;
            }
        }
    }
    placed.retain(|(_, block)| wanted(block.at));
    placed
}

/// Whether a list has something in it that only this mod does, or does as the original does it.
pub fn is_ours(world: &World, value: &Value) -> bool {
    fn look(world: &World, value: &Value, depth: u32) -> bool {
        if depth > 32 {
            return true;
        }
        match value {
            Value::String(name) => {
                let registry = world.registries.get("processor_lists");
                registry.and_then(|all| all.read_only(&full(name))).is_some_and(|inside| has_ours(&inside))
            }
            inside => has_ours(inside),
        }
    }
    fn has_ours(value: &Value) -> bool {
        match value {
            Value::Object(fields) => {
                let named = |key: &str| fields.get(key).and_then(Value::as_str).and_then(ours).is_some();
                named("processor_type") || named("type") || fields.values().any(has_ours)
            }
            Value::Array(all) => all.iter().any(has_ours),
            _ => false,
        }
    }
    look(world, value, 0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::land::tests::{Field, Simple};
    use crate::placement::tests::{Both, Rules};
    use crate::world::tests::world;

    /// A row of 200 blocks of stone from x = 100 on, put down at `corner`: how many of each are left after `list`.
    fn put(list: Value, corner: At) -> std::collections::BTreeMap<String, usize> {
        let world = world(&[
            ("processor_lists", "a:dirt", json!({"processors": [{"processor_type": "lithostitched:block_swap", "blocks": {"stone": "dirt"}}]})),
            ("processor_lists", "a:sand", json!({"processors": [{"processor_type": "lithostitched:block_swap", "blocks": {"stone": "sand"}}]})),
        ]);
        let list = Reader { maker: &Simple, world: &world }.list(&json!([list])).unwrap();
        let mut ground = Both(Field::new("water"), Rules(true));
        let stone = ground.0.number("stone");
        let drawn: Vec<Drawn> = (0..200).map(|x| Drawn { at: [x, 0, 0], state: stone, has_data: false, becomes: None }).collect();
        let site = Site { at: corner, pivot: [100, 60, 0], seed: 7 };
        let list: Vec<&Processor> = list.iter().collect();
        let mut run = Run::new(&mut ground, site, &|_| true);
        let place = |at: At| std::array::from_fn(|n| at[n] + corner[n]);
        let placed = process(&list, &mut run, &drawn, &place, &|_| true);
        let mut count = std::collections::BTreeMap::new();
        for (_, block) in placed {
            *count.entry(ground.0.blocks.name(block.state).trim_start_matches("minecraft:").to_owned()).or_default() += 1;
        }
        count
    }

    fn all(name: &str) -> std::collections::BTreeMap<String, usize> {
        [(name.to_owned(), 200)].into()
    }

    const AT: At = [100, 60, 0];

    fn when(condition: Value) -> Value {
        json!({"processor_type": "lithostitched:condition", "if_true": condition, "then": {"processor_type": "lithostitched:discard_input"}})
    }

    #[test]
    fn each_changes_what_it_should() {
        assert_eq!(put(json!({"processor_type": "lithostitched:schedule_tick"}), AT), all("stone"));
        assert_eq!(put(json!({"processor_type": "lithostitched:discard_input"}), AT).len(), 0);
        assert_eq!(put(json!({"processor_type": "lithostitched:block_swap", "blocks": {"stone": "sand", "sand": "dirt"}}), AT), all("sand"));
        assert_eq!(put(json!({"processor_type": "lithostitched:reference", "processor_lists": "a:dirt"}), AT), all("dirt"));
        assert_eq!(put(json!({"processor_type": "lithostitched:internal/unbound_reference", "name": "a:sand"}), AT), all("sand"));
        assert_eq!(put(json!({"processor_type": "lithostitched:internal/unbound_reference", "name": "a:nowhere"}), AT), all("stone"));
        assert_eq!(put(json!({"processor_type": "lithostitched:set_block", "state_provider": {"block": "iron_ore"}}), AT), all("iron_ore"));
    }

    #[test]
    fn chance_goes_by_block_piece_or_structure() {
        let random = |mode: &str| json!({"processor_type": "lithostitched:apply_random", "mode": mode, "processor_lists": [{"data": "a:dirt", "weight": 3}, {"data": "a:sand", "weight": 1}]});
        let mixed = put(random("per_block"), AT);
        assert_eq!(mixed["dirt"] + mixed["sand"], 200);
        assert!((120..180).contains(&mixed["dirt"]), "{mixed:?}");
        // One draw for the whole piece, and another for the piece beside it.
        let pieces: BTreeSet<String> = (0..16).flat_map(|x| put(random("per_piece"), [x * 200, 60, 0])).map(|(name, count)| {
            assert_eq!(count, 200);
            name
        }).collect();
        assert_eq!(pieces.len(), 2);
        // Every piece of a structure gets the same.
        let structure: BTreeSet<String> = (0..16).flat_map(|x| put(random("per_structure"), [x * 200, 60, 0])).map(|(name, _)| name).collect();
        assert_eq!(structure.len(), 1);
    }

    #[test]
    fn conditions_ask_about_the_block_and_its_place() {
        let gone = |condition: Value, corner: At| put(when(condition), corner).is_empty();
        let blocks = |name: &str, how: &str| json!({"type": "lithostitched:matching_blocks", "blocks": name, "match_type": how});
        assert!(gone(blocks("stone", "input"), AT) && !gone(blocks("water", "input"), AT));
        assert!(gone(blocks("water", "location"), AT) && !gone(blocks("stone", "location"), AT));
        let not = |condition: Value| json!({"type": "lithostitched:not", "condition": condition});
        assert!(!gone(not(json!({"type": "lithostitched:true"})), AT));
        let both = [blocks("stone", "input"), blocks("stone", "location")];
        assert!(!gone(json!({"type": "lithostitched:all_of", "conditions": both}), AT));
        assert!(gone(json!({"type": "lithostitched:any_of", "conditions": both}), AT));
        let cold = |position: &str| json!({"type": "lithostitched:matching_biomes", "biomes": "a:cold", "position": position});
        assert!(gone(cold("piece"), [-300, 60, 0]) && !gone(cold("structure_start"), [-300, 60, 0]));
        assert_eq!(put(when(cold("block")), [-50, 60, 0])["stone"], 150);
        let some = put(when(json!({"type": "lithostitched:random_chance", "chance": 0.25})), AT)["stone"];
        assert!((125..175).contains(&some), "{some}");
    }
}
