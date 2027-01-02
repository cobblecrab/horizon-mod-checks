// Puts down a building with block changers of this mod: `fnr_litho_pieces`. The game only sees a feature. This finds out
// which piece it stands for, and does what the game does with a piece, with this mod's changers in between.
use ::horizon_core::nbt::{Compound, JavaString, Tag};
use ::horizon_core::position::ChunkPos;
use ::horizon_world::registry::BlockStateId;
use ::horizon_world::worldgen::structure::jigsaw::{PoolElement, PoolPiece, Projection};
use ::horizon_world::worldgen::structure::processor::{PlaceSettings, placed_entity};
use ::horizon_world::worldgen::structure::start::{Piece, StructureStart};
use ::horizon_world::worldgen::structure::template::{EntityInfo, StructureTemplate};
use ::horizon_world::worldgen::structure::{Mirror, Rotation, StructureResources};
use ::mod_lithostitched::land::{At, Dice, Land, Side, Top};
use ::mod_lithostitched::placing::{self, Placing};
use ::mod_lithostitched::processors::{Block, Drawn, Edit, List, Processor, Reader, Run, Site, process};
use ::mod_lithostitched::serde_json::Value;
use ::std::cell::Cell;
use ::std::sync::{Arc, OnceLock};

use super::fnr_litho_engine::Live;
use super::fnr_litho_ground::Around;
use super::fnr_litho_structures::tag;
use super::fnr_litho_waiting as waiting;

type Outcome<T> = ::core::result::Result<T, String>;

/// A building of a pool.
pub struct Building {
    element: Value,
    name: String,
    ready: OnceLock<Option<Ready>>,
}

struct Ready {
    resources: Arc<StructureResources>,
    drawn: Drawing,
    list: List,
    /// The older kind leaves air out.
    legacy: bool,
    waterlogging: Option<bool>,
}

/// A building's file, ready for the block changers.
pub struct Drawing {
    pub template: Arc<StructureTemplate>,
    palettes: Vec<OnceLock<Vec<Drawn>>>,
}

impl Drawing {
    pub fn new(template: Arc<StructureTemplate>) -> Self {
        let palettes = template.palettes().iter().map(|_| OnceLock::new()).collect();
        Self { template, palettes }
    }
    pub fn blocks(&self, palette: usize, resources: &StructureResources) -> &[Drawn] {
        self.palettes[palette].get_or_init(|| {
            let becomes = |state: BlockStateId, nbt: &Compound| {
                if !resources.is_jigsaw(state) {
                    return None;
                }
                let text = match nbt.get(&JavaString::from("final_state")) {
                    Some(Tag::String(text)) => text.to_string_lossy().to_string(),
                    _ => "minecraft:air".to_owned(),
                };
                Some(state_of(resources, &text))
            };
            let blocks = self.template.palettes()[palette].blocks();
            let drawn = blocks.map(|block| Drawn {
                at: block.pos,
                state: block.state.0,
                has_data: block.nbt.is_some(),
                becomes: block.nbt.and_then(|nbt| becomes(block.state, nbt)),
            });
            drawn.collect()
        })
    }
}

/// `minecraft:lever[facing=east]`. Nothing for one that isn't there, and for the block that leaves the world's own.
fn state_of(resources: &StructureResources, text: &str) -> Option<u32> {
    let text = text.split('{').next().unwrap_or(text).trim();
    let (name, properties) = match text.split_once('[') {
        Some((name, rest)) => (name, rest.strip_suffix(']')?),
        None => (text, ""),
    };
    let name = ::mod_lithostitched::json::full(name);
    if name == "minecraft:structure_void" {
        return None;
    }
    let registry = resources.registry;
    let mut state = registry.state(registry.default_state(&name)?)?.clone();
    for one in properties.split(',').filter(|one| !one.trim().is_empty()) {
        let (key, value) = one.split_once('=')?;
        if !state.properties.contains_key(key.trim()) {
            return None;
        }
        state.properties.insert(key.trim().into(), value.trim().into());
    }
    registry.id(&state).map(|state| state.0)
}

::std::thread_local! {
    /// The last piece that was put down by this thread: the chunk, where the structure starts, and its number there. Two
    /// pieces can have the same building at the same place.
    static LAST: Cell<([i32; 2], [i32; 2], usize)> = const { Cell::new(([0; 2], [0; 2], usize::MAX)) };
}

/// Whether an element has the feature of this name in it.
fn has(element: &PoolElement, name: &str) -> bool {
    match element {
        PoolElement::Feature { feature, .. } => feature == name,
        PoolElement::List { elements, .. } => elements.iter().any(|one| has(one, name)),
        _ => false,
    }
}

fn matches_terrain(element: &PoolElement) -> bool {
    match element {
        PoolElement::Feature { projection, .. } | PoolElement::List { projection, .. } | PoolElement::Single { projection, .. } => {
            *projection == Projection::TerrainMatching
        }
        PoolElement::Empty => true,
    }
}

/// The middle of the first piece's floor: the place Java calls the start of a structure.
pub fn pivot(pieces: &[Piece]) -> At {
    let Some(first) = pieces.first() else { return [0; 3] };
    let area = first.bounding_box();
    let center = area.center();
    [center[0], area.min[1], center[2]]
}

fn placing(piece: &PoolPiece, pivot: At, open: [At; 2], keep_jigsaws: bool) -> Placing {
    Placing {
        turn: TURNS.iter().position(|(_, turn)| *turn == piece.rotation).unwrap_or_default(),
        waterlogging: piece.waterlogging,
        pivot,
        matches_terrain: matches_terrain(&piece.element),
        keep_jigsaws,
        open,
    }
}

/// The names of an element's features, in the order in which they're put down.
fn names(element: &PoolElement, found: &mut Vec<String>) {
    match element {
        PoolElement::Feature { feature, .. } => found.push(feature.clone()),
        PoolElement::List { elements, .. } => elements.iter().for_each(|one| names(one, found)),
        _ => {}
    }
}

fn expect(piece: &PoolPiece, placing: Placing, steps: &mut Vec<placing::Step>) {
    let mut found = Vec::new();
    names(&piece.element, &mut found);
    steps.extend(found.into_iter().map(|name| (name, piece.position, placing)));
}

/// A command puts down this structure now, chunk by chunk, between these heights.
pub fn structure_comes(start: &StructureStart, bottom: i32, top: i32) {
    let (min, max) = (start.bounding_box.min, start.bounding_box.max);
    let mut steps = Vec::new();
    for x in min[0] >> 4..=max[0] >> 4 {
        for z in min[2] >> 4..=max[2] >> 4 {
            let open = [[x << 4, bottom, z << 4], [(x << 4) + 15, top, (z << 4) + 15]];
            for piece in &start.pieces {
                let Piece::Pool(pool) = piece else { continue };
                if piece.bounding_box().intersects(&::horizon_core::bounding_box::BoundingBox::new(open[0], open[1])) {
                    expect(pool, placing(pool, pivot(&start.pieces), open, false), &mut steps);
                }
            }
        }
    }
    placing::expect(steps);
}

/// A command or a jigsaw block puts down these pieces now, each at once.
pub fn pieces_come(pieces: &[PoolPiece], pivot: At, keep_jigsaws: bool) {
    let mut steps = Vec::new();
    for piece in pieces {
        expect(piece, placing(piece, pivot, [[i32::MIN; 3], [i32::MAX; 3]], keep_jigsaws), &mut steps);
    }
    placing::expect(steps);
}

impl Building {
    pub fn read(value: &Value) -> Self {
        let element = value["element"].clone();
        Self { name: ::mod_lithostitched::jigsaw::part_name(&element), element, ready: OnceLock::new() }
    }

    fn ready(&self, live: &Live) -> Option<&Ready> {
        let read = || -> Outcome<Ready> {
            let resources = live.structures_kept.resources(live).ok_or("no buildings")?;
            let location = self.element["location"].as_str().ok_or("location: not a string")?;
            let reader = Reader { maker: &*live.maker, world: &live.made.world };
            let kind = ::mod_lithostitched::json::full(self.element["element_type"].as_str().unwrap_or_default());
            Ok(Ready {
                drawn: Drawing::new(resources.lazy_template(location).arc().clone()),
                resources,
                list: reader.list(&self.element["processors"])?,
                legacy: kind == "minecraft:legacy_single_pool_element",
                waterlogging: self.element["override_liquid_settings"].as_str().map(|word| word != "ignore_waterlogging"),
            })
        };
        let warn = |error: String| ::log::warn!("Lithostitched: building {}: {error}", self.element["location"]);
        self.ready.get_or_init(|| read().map_err(warn).ok()).as_ref()
    }

    /// The piece at this place in the chunk that is being filled.
    fn find(&self, around: &mut Around, chunk: [i32; 2], at: At) -> Option<Placing> {
        let starts = around.planner().structures(ChunkPos { x: chunk[0], z: chunk[1] });
        let mut pieces = Vec::new();
        for start in &starts {
            for (number, piece) in start.pieces.iter().enumerate() {
                if let Piece::Pool(piece) = piece
                    && piece.position == at
                    && has(&piece.element, &self.name)
                {
                    pieces.push((([start.chunk.x, start.chunk.z], number), start, piece));
                }
            }
        }
        let (last_chunk, last_start, last_number) = LAST.get();
        let after = |piece: &&(([i32; 2], usize), _, _)| last_chunk == chunk && piece.0 > (last_start, last_number);
        let (key, start, piece) =
            if pieces.len() > 1 { pieces.iter().find(after).or(pieces.first())? } else { pieces.first()? };
        LAST.set((chunk, key.0, key.1));
        let (x, z) = (chunk[0] << 4, chunk[1] << 4);
        let open = [[x, around.bottom() + 1, z], [x + 15, around.top(), z + 15]];
        Some(placing(piece, pivot(&start.pieces), open, false))
    }

    pub fn place(&self, live: &Live, around: &mut Around, dice: &mut dyn Dice, at: At) -> bool {
        let found = placing::next(&self.name, at).or_else(|| {
            let chunk = filled(around, at)?;
            self.find(around, chunk, at)
        });
        let Some(found) = found else {
            ::log::warn!("Lithostitched: no piece at {at:?} for {}", self.element["location"]);
            return false;
        };
        let Some(ready) = self.ready(live) else { return false };
        let ignore = Processor::Ignore(match ready.legacy {
            true => vec!["minecraft:structure_block".into(), "minecraft:air".into()],
            false => vec!["minecraft:structure_block".into()],
        });
        let gravity = Processor::Gravity(Top::WorldSurfaceWg, -1);
        let mut list: Vec<&Processor> = Vec::new();
        list.extend((!ready.legacy).then_some(&ignore));
        list.extend((!found.keep_jigsaws).then_some(&Processor::Jigsaws));
        list.extend(&ready.list);
        list.extend(found.matches_terrain.then_some(&gravity));
        list.extend(ready.legacy.then_some(&ignore));
        let order = Order {
            resources: &ready.resources,
            drawing: &ready.drawn,
            list: &list,
            turn: TURNS[found.turn].1,
            mirror: Mirror::None,
            around: [0; 3],
            waterlogging: ready.waterlogging.unwrap_or(found.waterlogging),
            finalize: true,
            pivot: found.pivot,
        };
        put(&order, around, dice, at, Some(found.open))
    }
}

/// The chunk that is being filled: the middle one of the nine that can be written in.
fn filled(around: &mut Around, at: At) -> Option<[i32; 2]> {
    // A piece reaches 128 blocks from the start of its structure at most, and its corner is on it.
    let (x, z) = (at[0] >> 4, at[2] >> 4);
    let mut chunks = (0..=17).flat_map(|far: i32| {
        (-far..=far).flat_map(move |dx| (-far..=far).map(move |dz| (dx, dz))).filter(move |(dx, dz)| dx.abs().max(dz.abs()) == far)
    });
    let (dx, dz) = chunks.find(|(dx, dz)| around.open([x + dx, z + dz]))?;
    let (mut x, mut z) = (x + dx, z + dz);
    while around.open([x - 1, z]) {
        x -= 1;
    }
    while around.open([x, z - 1]) {
        z -= 1;
    }
    Some([x + 1, z + 1])
}

/// Everything about putting down one building.
pub struct Order<'a> {
    pub resources: &'a StructureResources,
    pub drawing: &'a Drawing,
    pub list: &'a [&'a Processor],
    pub turn: Rotation,
    pub mirror: Mirror,
    /// The place in the building it turns around.
    pub around: At,
    pub waterlogging: bool,
    /// Whether its creatures get what a new one gets.
    pub finalize: bool,
    pub pivot: At,
}

/// `StructureTemplate.placeInWorld`, for a piece of a structure, which goes in what is `open`, or for a building that stands
/// by itself. That one goes in everything that can be written in, uses the same dice for all its blocks, and its blocks look at what is around them.
fn put(order: &Order, ground: &mut Around, dice: &mut dyn Dice, at: At, open: Option<[At; 2]>) -> bool {
    let Order { resources, drawing, .. } = order;
    let template = &drawing.template;
    let palettes = template.palettes().len();
    if palettes == 0 {
        return false;
    }
    let palette = match open {
        Some(_) => palette_at(at, palettes),
        None => dice.below(palettes as i32) as usize,
    };
    let drawn = drawing.blocks(palette, resources);
    if drawn.is_empty() && template.entities.is_empty() || template.size.iter().any(|size| *size < 1) {
        return false;
    }
    let (bottom, top) = (ground.bottom(), ground.top());
    let inside = |at: At| match open {
        Some(open) => placing::within(open, at),
        None => (bottom..=top).contains(&at[1]),
    };
    let place = |one: At| {
        let one = StructureTemplate::transform(one, order.mirror, order.turn, order.around);
        ::core::array::from_fn(|n| one[n] + at[n])
    };
    let full = |state: u32| resources.transforms.full_block(BlockStateId(state));
    let site = Site { at, pivot: order.pivot, seed: ground.seed() };
    let shared: Option<&mut dyn Dice> = if open.is_none() { Some(&mut *dice) } else { None };
    let blocks = process(order.list, &mut Run::new(ground, site, &full).with_dice(shared), drawn, &place, &inside);
    let mut placed = Vec::new();

    let dimension = ground.planner().dimension.clone();
    let source = |state: u32| resources.source_fluid(BlockStateId(state));
    let water = |ground: &Around, state: u32| {
        let blocks = ground.blocks();
        blocks.name(state) == "minecraft:water" || blocks.property(state, "waterlogged") == Some("true")
    };
    let (mut to_fill, mut locked) = (Vec::new(), Vec::new());
    let template_blocks = &template.palettes()[palette];
    let raw: Vec<Option<&Compound>> = template_blocks.blocks().map(|block| block.nbt).collect();
    for (number, Block { at, state, data }) in blocks {
        let before = order.waterlogging.then(|| ground.state(at));
        let state = resources.transforms.mirror_at(BlockStateId(state), at, order.mirror);
        let state = resources.transforms.rotate_at(state, at, order.turn).0;
        // The game first clears what is in the block.
        if data.is_some() {
            ground.reaches(at);
        }
        if !ground.put(at, state) {
            continue;
        }
        if open.is_none() {
            placed.push(at);
        }
        match data {
            Some(data) if kind_of(ground.blocks().name(state)).is_some() => {
                let mut nbt = raw[number].filter(|_| data.from_file).cloned().unwrap_or_default();
                for edit in data.edits {
                    match edit {
                        Edit::Loot(table, seed) => {
                            nbt.insert("LootTable".into(), Tag::String(table.as_str().into()));
                            nbt.insert("LootTableSeed".into(), Tag::Long(seed));
                        }
                        Edit::Add(more) => {
                            if let Tag::Compound(more) = tag(&more) {
                                merge(&mut nbt, more);
                            }
                        }
                    }
                }
                if resources.transforms.loot_container(BlockStateId(state)) {
                    nbt.insert("LootTableSeed".into(), Tag::Long(dice.long()));
                }
                if let Some(transform) = resources.registry.structure_block_entity_transform.get() {
                    transform.transform(at, &mut nbt, order.turn, order.mirror);
                }
                // Java makes what belongs to the block, whatever the file calls it. The game compares the two.
                if let Some(kind) = kind_of(ground.blocks().name(state)) {
                    nbt.insert("id".into(), Tag::String(kind.as_str().into()));
                }
                waiting::put(&dimension, at, nbt);
            }
            _ => waiting::forget(&dimension, at),
        }
        if let Some(before) = before {
            if source(state) {
                locked.push(at);
            } else if let Some(wet) = wet(ground, state) {
                if water(ground, before) {
                    ground.put(at, wet);
                    waiting::flow(&dimension, at);
                } else if !source(before) {
                    to_fill.push(at);
                }
            }
        }
    }
    // Water beside a block runs into it, and from there into the next.
    let mut more = true;
    while more && !to_fill.is_empty() {
        more = false;
        let mut left = Vec::new();
        for at in ::core::mem::take(&mut to_fill) {
            let mut fluid = ground.state(at);
            for side in [Side::Up, Side::North, Side::East, Side::South, Side::West] {
                if source(fluid) {
                    break;
                }
                let next = ::mod_lithostitched::land::beside(at, side);
                let there = ground.state(next);
                if source(there) && !locked.contains(&next) {
                    fluid = there;
                }
            }
            let state = ground.state(at);
            match wet(ground, state) {
                Some(wet) if source(fluid) && water(ground, fluid) => {
                    ground.put(at, wet);
                    waiting::flow(&dimension, at);
                    more = true;
                }
                _ => left.push(at),
            }
        }
        to_fill = left;
    }
    for (at, side) in edges(&placed) {
        ground.meet(at, side);
    }
    for at in placed {
        ground.look_around(at);
    }
    if !template.entities.is_empty() {
        let mut settings = PlaceSettings::new(order.turn);
        settings.mirror = order.mirror;
        settings.pivot = order.around;
        settings.finalize_entities = order.finalize;
        for one in &template.entities {
            let there = place(one.block_pos);
            if inside(there) {
                let copy = EntityInfo { pos: one.pos, block_pos: one.block_pos, nbt: one.nbt.clone() };
                waiting::creature(&dimension, [there[0] >> 4, there[2] >> 4], placed_entity(copy, at, &settings));
            }
        }
    }
    true
}

/// `StructurePlaceSettings.getRandomPalette` without dice of its own.
fn palette_at(at: At, palettes: usize) -> usize {
    ::mod_lithostitched::random::Legacy::for_place(at).below(palettes as i32) as usize
}

/// A building that a feature puts down.
pub struct Loose {
    template: String,
    processors: Value,
    turn: Option<Rotation>,
    waterlogging: bool,
    jigsaw: Option<String>,
    ready: OnceLock<Option<Ready>>,
}

const TURNS: [(&str, Rotation); 4] = [
    ("none", Rotation::None),
    ("clockwise_90", Rotation::Clockwise90),
    ("180", Rotation::Clockwise180),
    ("counterclockwise_90", Rotation::Counterclockwise90),
];

impl Loose {
    pub fn read(value: &Value) -> Outcome<Self> {
        let turn = match value.get("rotation") {
            Some(turn) => {
                let known = TURNS.iter().find(|(name, _)| turn.as_str() == Some(name));
                Some(known.ok_or_else(|| format!("Unknown rotation {turn}"))?.1)
            }
            None => None,
        };
        let name = |key: &str| value[key].as_str().map(::mod_lithostitched::json::full);
        Ok(Self {
            template: name("template").ok_or("No key template")?,
            processors: value.get("processors").ok_or("No key processors")?.clone(),
            turn,
            waterlogging: value["liquid_settings"].as_str() != Some("ignore_waterlogging"),
            jigsaw: name("start_jigsaw_name"),
            ready: OnceLock::new(),
        })
    }

    fn ready(&self, live: &Live) -> Option<&Ready> {
        let read = || -> Outcome<Ready> {
            let resources = live.structures_kept.resources(live).ok_or("no buildings")?;
            let reader = Reader { maker: &*live.maker, world: &live.made.world };
            Ok(Ready {
                drawn: Drawing::new(resources.lazy_template(&self.template).arc().clone()),
                resources,
                list: reader.list(&self.processors)?,
                legacy: false,
                waterlogging: None,
            })
        };
        let warn = |error: String| ::log::warn!("Lithostitched: building {}: {error}", self.template);
        self.ready.get_or_init(|| read().map_err(warn).ok()).as_ref()
    }

    /// `StructureTemplateFeature.place`.
    pub fn place(&self, live: &Live, around: &mut Around, dice: &mut dyn Dice, origin: At) -> bool {
        // The dice roll too when the file says how it's turned.
        let turn = TURNS[dice.below(4) as usize].1;
        let turn = self.turn.unwrap_or(turn);
        let Some(ready) = self.ready(live) else { return false };
        let at = match &self.jigsaw {
            Some(name) => {
                let [x, y, z] = ready.jigsaw(name, turn, origin).unwrap_or_default();
                [origin[0] - x, origin[1] - y, origin[2] - z]
            }
            None => origin,
        };
        let list: Vec<&Processor> = ready.list.iter().collect();
        let order = Order {
            resources: &ready.resources,
            drawing: &ready.drawn,
            list: &list,
            turn,
            mirror: Mirror::None,
            around: [0; 3],
            waterlogging: self.waterlogging,
            finalize: false,
            pivot: at,
        };
        put(&order, around, dice, at, None);
        true
    }
}

impl Ready {
    /// How far the jigsaw block of this name is from the corner of the turned building.
    fn jigsaw(&self, wanted: &str, turn: Rotation, origin: At) -> Option<At> {
        let palettes = self.drawn.template.palettes();
        if palettes.is_empty() {
            return None;
        }
        let mut blocks = palettes[palette_at(origin, palettes.len())].blocks();
        let named = |nbt: Option<&Compound>| match nbt?.get(&JavaString::from("name")) {
            Some(Tag::String(name)) => Some(::mod_lithostitched::json::full(&name.to_string_lossy()) == wanted),
            _ => None,
        };
        let found = blocks.find(|block| self.resources.is_jigsaw(block.state) && named(block.nbt) == Some(true))?;
        Some(StructureTemplate::transform(found.pos, Mirror::None, turn, [0; 3]))
    }
}

/// The outer sides of a heap of blocks, in the order of `DiscreteVoxelShape.forAllFaces`.
fn edges(blocks: &[At]) -> Vec<(At, Side)> {
    let Some(first) = blocks.first() else { return Vec::new() };
    let low = blocks.iter().fold(*first, |low, at| ::core::array::from_fn(|n| low[n].min(at[n])));
    let high = blocks.iter().fold(*first, |high, at| ::core::array::from_fn(|n| high[n].max(at[n])));
    let full: ::std::collections::HashSet<At> = blocks.iter().copied().collect();
    let mut found = Vec::new();
    // Which way it goes last, and before that; and the two sides it meets on its way.
    for ([a, b, c], sides) in
        [([0, 1, 2], [Side::North, Side::South]), ([2, 0, 1], [Side::Down, Side::Up]), ([1, 2, 0], [Side::West, Side::East])]
    {
        for one in low[a]..=high[a] {
            for two in low[b]..=high[b] {
                let place = |three: i32| {
                    let mut at = [0; 3];
                    (at[a], at[b], at[c]) = (one, two, three);
                    at
                };
                let mut last = false;
                for three in low[c]..=high[c] + 1 {
                    let now = full.contains(&place(three));
                    if now && !last {
                        found.push((place(three), sides[0]));
                    } else if last && !now {
                        found.push((place(three - 1), sides[1]));
                    }
                    last = now;
                }
            }
        }
    }
    found
}

/// The same block with water in it, if it can hold that and doesn't.
fn wet(ground: &Around, state: u32) -> Option<u32> {
    let blocks = ground.blocks();
    let dry = blocks.property(state, "waterlogged") == Some("false");
    let double = blocks.name(state).ends_with("_slab") && blocks.property(state, "type") == Some("double");
    (dry && !double).then(|| blocks.with(state, "waterlogged", "true"))
}

/// What belongs to a block that can hold something, such as `minecraft:barrel`.
pub fn kind_of(block: &str) -> Option<String> {
    let game = ::horizon_client::containers::BlockEntity::for_block(block);
    let game = game.map(|entity| ::horizon_client::save::block_entity_id(&entity, block).to_string());
    game.or_else(|| ::horizon_client::block_entity_types::type_for(block).map(str::to_owned))
}

/// `CompoundTag.merge`.
pub fn merge(into: &mut Compound, more: Compound) {
    for (key, value) in more {
        match (into.get_mut(&key), value) {
            (Some(Tag::Compound(mine)), Tag::Compound(theirs)) => merge(mine, theirs),
            (_, value) => {
                into.insert(key, value);
            }
        }
    }
}
