// Pieces of the game's own structures, with this mod's block changers in between: `fnr_litho_changed`. The game puts a
// piece down as it always does. It only gets another world to do it in, which changes each block on its way.
use ::horizon_core::bounding_box::BoundingBox;
use ::horizon_core::density::RigidPiece;
use ::horizon_core::geometry::Direction;
use ::horizon_core::nbt::{Compound, JavaString, Tag};
use ::horizon_core::position::ChunkPos;
use ::horizon_world::fluid::{FluidKind, FluidState};
use ::horizon_world::heightmap::HeightmapType;
use ::horizon_world::registry::BlockStateId;
use ::horizon_world::worldgen::biome::BiomeId;
use ::horizon_world::worldgen::structure::StructureResources;
use ::horizon_world::worldgen::structure::legacy::{LegacyPiece, PieceContext, PieceRandom, PieceWorld, Result, state as state_of};
use ::horizon_world::worldgen::structure::processor::{PlaceSettings, ProcessorRandom};
use ::horizon_world::worldgen::structure::start::{Piece, StructureStart};
use ::horizon_world::worldgen::structure::template::StructureTemplate;
use ::mod_lithostitched::land::{At, Land};
use ::mod_lithostitched::processors::{Block, Drawn, Edit, List, Processor, Reader, Run, Site, process};
use ::mod_lithostitched::random::Legacy;
use ::mod_lithostitched::serde_json::{Value, json};
use ::mod_lithostitched::structures::{blocks_list, templates_list};
use ::std::cell::Cell;
use ::std::collections::HashMap;
use ::std::sync::{Arc, OnceLock, Weak};

use super::fnr_litho_engine::{Live, lock};
use super::fnr_litho_ground::{Around, Shown};
use super::fnr_litho_monument::MonumentBuilding;
use super::fnr_litho_pieces::{kind_of, merge};
use super::fnr_litho_structures::tag;

type Outcome<T> = ::core::result::Result<T, String>;

/// On top of how a block is put down: one of the bits around a ruined portal.
pub const EXTRA: i32 = 1 << 30;

/// The changers of one piece.
#[derive(Default)]
struct How {
    /// For the blocks of its file, with what the game itself does to them. `None` leaves it all to the game.
    file: Option<List>,
    /// For the blocks that code puts down.
    blocks: List,
    /// For what the structure adds once all of its pieces are there.
    after: List,
    /// The blocks that a mineshaft's logs and chains can begin at, besides its planks.
    long: Vec<String>,
}

pub fn part(tag: &Compound, key: &str) -> i32 {
    match tag.get(&JavaString::from(key)) {
        Some(Tag::Int(part)) => *part,
        Some(Tag::Byte(part)) => i32::from(*part),
        _ => 0,
    }
}

pub fn text(tag: &Compound, key: &str) -> String {
    match tag.get(&JavaString::from(key)) {
        Some(Tag::String(text)) => text.to_string_lossy().to_string(),
        _ => String::new(),
    }
}

fn number(tag: &Compound, key: &str) -> f32 {
    match tag.get(&JavaString::from(key)) {
        Some(Tag::Float(bits)) => f32::from_bits(*bits),
        Some(Tag::Double(bits)) => f64::from_bits(*bits) as f32,
        _ => 0.0,
    }
}

fn ignore(air: bool) -> Value {
    let blocks = if air { json!(["minecraft:structure_block", "minecraft:air"]) } else { json!(["minecraft:structure_block"]) };
    json!({"processor_type": "minecraft:block_ignore", "blocks": blocks})
}

fn rule(block: &str, chance: Option<f32>, becomes: &str) -> Value {
    let input = match chance {
        Some(chance) => json!({"predicate_type": "minecraft:random_block_match", "block": block, "probability": chance}),
        None => json!({"predicate_type": "minecraft:block_match", "block": block}),
    };
    json!({"input_predicate": input, "location_predicate": {"predicate_type": "minecraft:always_true"}, "output_state": becomes})
}

/// What the game does to the blocks of a piece's file, before this mod.
fn game(piece: &Compound) -> Vec<Value> {
    match text(piece, "id").as_str() {
        "minecraft:shipwreck" | "minecraft:nefos" => vec![ignore(true)],
        "minecraft:ecp" => vec![ignore(part(piece, "OW") == 0)],
        "minecraft:orp" => {
            let warm = text(piece, "BiomeType") == "WARM";
            let (block, sandy, table) = match warm {
                true => ("minecraft:sand", "minecraft:suspicious_sand", "minecraft:archaeology/ocean_ruin_warm"),
                false => ("minecraft:gravel", "minecraft:suspicious_gravel", "minecraft:archaeology/ocean_ruin_cold"),
            };
            let mut hidden = rule(block, None, sandy);
            hidden["block_entity_modifier"] = json!({"type": "minecraft:append_loot", "loot_table": table});
            vec![
                json!({"processor_type": "minecraft:block_rot", "integrity": number(piece, "Integrity")}),
                ignore(true),
                json!({"processor_type": "minecraft:capped", "limit": 5, "delegate": {"processor_type": "minecraft:rule", "rules": [hidden]}}),
            ]
        }
        "minecraft:rupo" => {
            let empty = Compound::new();
            let inside = match piece.get(&JavaString::from("Properties")) {
                Some(Tag::Compound(inside)) => inside,
                _ => &empty,
            };
            let cold = part(inside, "cold") != 0;
            let mut rules = vec![rule("minecraft:gold_block", Some(0.3), "minecraft:air")];
            rules.push(match text(piece, "VerticalPlacement").as_str() {
                "on_ocean_floor" => rule("minecraft:lava", None, "minecraft:magma_block"),
                _ if cold => rule("minecraft:lava", None, "minecraft:netherrack"),
                _ => rule("minecraft:lava", Some(0.2), "minecraft:magma_block"),
            });
            if !cold {
                rules.push(rule("minecraft:netherrack", Some(0.07), "minecraft:magma_block"));
            }
            let mut all = vec![
                ignore(part(inside, "air_pocket") == 0),
                json!({"processor_type": "minecraft:rule", "rules": rules}),
                json!({"processor_type": "minecraft:block_age", "mossiness": number(inside, "mossiness")}),
                json!({"processor_type": "minecraft:protected_blocks", "value": "#minecraft:features_cannot_replace"}),
                json!({"processor_type": "minecraft:lava_submerged_block"}),
            ];
            if part(inside, "replace_with_blackstone") != 0 {
                all.push(json!({"processor_type": "minecraft:blackstone_replace"}));
            }
            all
        }
        _ => vec![ignore(false)],
    }
}

impl How {
    fn read(live: &Live, kind: &str, own: bool, piece: &Compound) -> Outcome<Self> {
        let world = &live.made.world;
        let reader = Reader { maker: &*live.maker, world };
        let list = |name: Option<&str>| {
            let Some(name) = name.map(|name| format!("lithostitched:{name}")) else { return List::new() };
            if world.registries.get("processor_lists").is_none_or(|all| all.read_only(&name).is_none()) {
                return List::new();
            }
            let warn = |error: String| ::log::warn!("Lithostitched: processor list {name}: {error}");
            reader.list(&Value::String(name.clone())).map_err(warn).unwrap_or_default()
        };
        // Blocks that code puts down come one at a time, so a limit on how many are changed never gets to its work.
        let named = templates_list(kind, text(piece, "BiomeType") == "WARM").filter(|_| world.breaks_parity);
        let more = list(named);
        let file = if own || !more.is_empty() {
            let mut all = reader.list(&json!({"processors": game(piece)}))?;
            all.push(Processor::Several(more));
            Some(all)
        } else {
            None
        };
        let long = matches!(kind, "minecraft:mineshaft").then(|| world.tag("block", "lithostitched:supports_mineshaft_extension"));
        let after = matches!(kind, "minecraft:desert_pyramid" | "minecraft:woodland_mansion").then_some("desert_temple");
        Ok(Self { file, blocks: list(blocks_list(kind)), after: list(after), long: long.unwrap_or_default() })
    }
}

/// The box of the room that a monument is busy with. It's one piece to the game, and many to the original.
type Room = Cell<Option<BoundingBox>>;

/// A piece as the game made it, or as it read it from a saved world.
pub enum Inner {
    Made(Box<dyn LegacyPiece>),
    Read(Arc<StructureStart>, usize),
}

/// A piece whose blocks change on their way.
pub struct Changed {
    inner: Inner,
    live: Weak<Live>,
    kind: String,
    /// Whether this mod started it: then the game doesn't do anything to its blocks by itself.
    own: bool,
    dimension: String,
    how: OnceLock<Option<How>>,
    /// Biomes where a mineshaft leaves everything as it is, for one that was read again: the game forgets them.
    blocked: Vec<String>,
}

impl ::core::fmt::Debug for Changed {
    fn fmt(&self, to: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
        write!(to, "Changed({:?})", self.piece())
    }
}

impl Changed {
    pub fn new(live: &Arc<Live>, kind: &str, own: bool, dimension: &str, inner: Inner) -> Self {
        let again = matches!(inner, Inner::Read(..)) && kind == "minecraft:mineshaft";
        let blocked = if again { live.made.world.tag("worldgen/biome", "minecraft:mineshaft_blocking") } else { Vec::new() };
        let live = Arc::downgrade(live);
        Self { inner, live, kind: kind.to_owned(), own, dimension: dimension.to_owned(), how: OnceLock::new(), blocked }
    }

    fn piece(&self) -> &dyn LegacyPiece {
        match &self.inner {
            Inner::Made(piece) => &**piece,
            Inner::Read(start, number) => match &start.pieces[*number] {
                Piece::Legacy(piece) => &**piece,
                Piece::Pool(_) => unreachable!("only the others are asked for"),
            },
        }
    }

    fn act(&self, context: &mut PieceContext<'_>, after: bool, act: &dyn Fn(&mut PieceContext<'_>, &Room) -> Result<()>) -> Result<()> {
        let live = self.live.upgrade();
        let how = live.as_ref().and_then(|live| {
            let read = || {
                let how = How::read(live, &self.kind, self.own, &self.piece().save().unwrap_or_default());
                how.map_err(|error| ::log::warn!("Lithostitched: {}: {error}", self.kind)).ok()
            };
            self.how.get_or_init(read).as_ref()
        });
        let (Some(live), Some(how)) = (live, how) else { return act(context, &Cell::new(None)) };
        let room = Cell::new(None);
        let skip = Cell::new(false);
        let mut world = Shim {
            chunk: [context.chunk.x, context.chunk.z],
            center: context.chunk_box.center(),
            world: &mut *context.world,
            resources: context.resources,
            live: &live,
            piece: self,
            how,
            reference: context.reference,
            after,
            skip: &skip,
            room: &room,
            column: None,
            hung: false,
        };
        let mut random = Drawing { inner: &mut *context.random, skip: &skip };
        let mut inside = PieceContext {
            world: &mut world,
            resources: context.resources,
            blocks: context.blocks,
            random: &mut random,
            chunk_box: context.chunk_box,
            chunk: context.chunk,
            reference: context.reference,
        };
        let answer = act(&mut inside, &room);
        // Some pieces are put down whole, and those after them too.
        let area = inside.chunk_box;
        context.chunk_box = area;
        answer
    }

    /// `MineShaftPiece.isInInvalidLocation`, as far as it goes about biomes.
    fn is_blocked(&self, context: &mut PieceContext<'_>) -> Result<bool> {
        if self.blocked.is_empty() {
            return Ok(false);
        }
        let (mine, chunk) = (self.piece().bounding_box(), context.chunk_box);
        let low: At = ::core::array::from_fn(|n| (mine.min[n] - 1).max(chunk.min[n]));
        let high: At = ::core::array::from_fn(|n| (mine.max[n] + 1).min(chunk.max[n]));
        let biome = context.world.biome(::core::array::from_fn(|n| (low[n] + high[n]) / 2))?;
        let data = self.live.upgrade().and_then(|live| lock(&live.data).upgrade());
        let name = data.and_then(|data| data.biome_names().get(biome.0 as usize).map(|name| name.to_string()));
        Ok(name.is_some_and(|name| self.blocked.contains(&name)))
    }
}

impl LegacyPiece for Changed {
    fn bounding_box(&self) -> BoundingBox {
        self.piece().bounding_box()
    }
    fn placed_bounding_box(&self) -> BoundingBox {
        self.piece().placed_bounding_box()
    }
    fn settles(&self) -> bool {
        self.piece().settles()
    }
    fn beardifier(&self) -> Option<RigidPiece> {
        self.piece().beardifier()
    }
    fn type_name(&self) -> &'static str {
        self.piece().type_name()
    }
    fn save(&self) -> Option<Compound> {
        self.piece().save()
    }
    fn post_process(&self, context: &mut PieceContext<'_>) -> Result<()> {
        if self.is_blocked(context)? {
            return Ok(());
        }
        self.act(context, false, &|context, room| {
            let filled = self.how.get().and_then(Option::as_ref).is_some_and(|how| !how.blocks.is_empty());
            if self.kind != "minecraft:ocean_monument" || !filled {
                return self.piece().post_process(context);
            }
            let area = self.piece().bounding_box();
            let way = match part(&self.piece().save().unwrap_or_default(), "O") {
                0 => Direction::South,
                1 => Direction::West,
                2 => Direction::North,
                _ => Direction::East,
            };
            let chunk = ChunkPos::new((area.min[0] + 29) >> 4, (area.min[2] + 29) >> 4);
            let monument = MonumentBuilding::regenerate_after_load(area, Some(way), chunk, context.world.seed()?);
            monument.place(context, &|area| room.set(Some(area)))
        })
    }
    fn after_place(&self, context: &mut PieceContext<'_>, pieces: &[BoundingBox]) -> Result<()> {
        self.act(context, true, &|context, _| self.piece().after_place(context, pieces))
    }
}

/// The game's random numbers. A chest draws one for what's in it, but not if a changer made something else of it.
struct Drawing<'a, 'b> {
    inner: &'a mut (dyn PieceRandom + 'b),
    skip: &'a Cell<bool>,
}

impl ProcessorRandom for Drawing<'_, '_> {
    fn float(&mut self) -> f32 {
        self.inner.float()
    }
    fn int(&mut self, bound: i32) -> i32 {
        self.inner.int(bound)
    }
    fn long(&mut self) -> i64 {
        if self.skip.take() { 0 } else { self.inner.long() }
    }
}

impl PieceRandom for Drawing<'_, '_> {
    fn boolean(&mut self) -> bool {
        self.inner.boolean()
    }
    fn double(&mut self) -> f64 {
        self.inner.double()
    }
    fn as_any(&mut self) -> &mut dyn ::std::any::Any {
        self.inner.as_any()
    }
}

/// The world, as the changers look at it.
struct ForPiece<'a, 'b> {
    world: &'a mut (dyn PieceWorld + 'b),
    live: &'a Live,
    dimension: &'a str,
    chunk: [i32; 2],
}

impl Shown for ForPiece<'_, '_> {
    fn block(&mut self, at: At) -> Option<BlockStateId> {
        self.world.block(at).ok()
    }
    fn near(&mut self, [x, _, z]: At) -> bool {
        (x >> 4).abs_diff(self.chunk[0]) <= 1 && (z >> 4).abs_diff(self.chunk[1]) <= 1
    }
    fn biome(&mut self, at: At) -> Option<String> {
        let biome = self.world.biome(at).ok()?;
        let data = lock(&self.live.data).upgrade()?;
        data.biome_names().get(biome.0 as usize).map(|name| name.to_string())
    }
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Option<i32> {
        self.world.height(kind, x, z).ok()
    }
    fn seed(&mut self) -> Option<i64> {
        self.world.seed().ok()
    }
    fn dimension(&mut self) -> Option<String> {
        Some(self.dimension.to_owned())
    }
    fn bottom(&mut self) -> Option<i32> {
        self.world.min_y().ok()
    }
    fn top(&mut self) -> Option<i32> {
        self.world.max_y().ok()
    }
}

/// The world a piece is put down in.
struct Shim<'a, 'b> {
    world: &'a mut (dyn PieceWorld + 'b),
    resources: &'a StructureResources,
    live: &'a Arc<Live>,
    piece: &'a Changed,
    how: &'a How,
    chunk: [i32; 2],
    center: At,
    reference: At,
    after: bool,
    skip: &'a Cell<bool>,
    room: &'a Room,
    /// The last block of a column that goes down: its place, itself, and where the column began in the piece.
    column: Option<(At, BlockStateId, At)>,
    /// Whether the last question was if something can hang there.
    hung: bool,
}

/// Where a place is in a piece that looks a way, as the piece counts.
fn local(area: &BoundingBox, way: i32, [x, y, z]: At) -> At {
    let (low, high) = (area.min, area.max);
    match way {
        0 => [x - low[0], y - low[1], z - low[2]],
        1 => [z - low[2], y - low[1], high[0] - x],
        2 => [x - low[0], y - low[1], high[2] - z],
        3 => [z - low[2], y - low[1], x - low[0]],
        _ => [x, y, z],
    }
}

/// Whether Java takes what belongs to one block for what belongs to another: some are kinds of the other.
fn fits(wanted: &str, there: Option<&str>) -> bool {
    there == Some(wanted)
        || (wanted, there) == ("minecraft:chest", Some("minecraft:trapped_chest"))
        || (wanted, there) == ("minecraft:dispenser", Some("minecraft:dropper"))
}

impl<'a> Shim<'a, '_> {
    fn name(&self, state: BlockStateId) -> &str {
        self.resources.registry.state(state).map_or("", |state| state.name.as_str())
    }

    /// `placeDoubleLowerOrUpperSupport` looks for planks right below a corridor's two sides. Whether that's the question,
    /// and the answer is one of the other blocks that will do.
    fn is_long(&self, at: At, state: BlockStateId) -> bool {
        let name = self.name(state);
        if matches!(name, "minecraft:water" | "minecraft:lava") || !self.how.long.iter().any(|long| long == name) {
            return false;
        }
        let area = self.piece.piece().bounding_box();
        let saved = self.piece.piece().save().unwrap_or_default();
        text(&saved, "id") == "minecraft:mscorridor"
            && at[1] == area.min[1] - 1
            && matches!(local(&area, part(&saved, "O"), at)[0], 0 | 2)
    }

    /// The changers for one block, where they think the piece is, and where the structure starts.
    fn changers(&self, at: At, flags: i32) -> Option<(&'a List, At, At)> {
        let how = self.how;
        if self.after {
            return Some((&how.after, self.center, self.center));
        }
        if let Some(room) = self.room.get() {
            // The original doesn't tell the rooms where the monument begins, so they take their own corner.
            return Some((&how.blocks, room.min, room.min)).filter(|_| flags == 2);
        }
        let corner = || self.piece.piece().placed_bounding_box().min;
        match self.piece.kind.as_str() {
            "minecraft:ruined_portal" if flags & EXTRA != 0 => Some((&how.blocks, at, at)),
            "minecraft:ruined_portal" => None,
            "minecraft:nether_fossil" if flags == 2 => Some((&how.blocks, corner(), corner())),
            // The original moves the box to the chest first.
            "minecraft:buried_treasure" if flags == 2 => Some((&how.blocks, at, self.reference)),
            _ if flags == 2 => Some((&how.blocks, corner(), self.reference)),
            _ => None,
        }
    }

    /// Where a block is in its piece, the way the piece counts.
    fn inside(&mut self, at: At, state: BlockStateId) -> At {
        let name = self.name(state).to_owned();
        let hung = ::core::mem::take(&mut self.hung);
        let nowhere = self.after
            || matches!(self.piece.kind.as_str(), "minecraft:ruined_portal" | "minecraft:nether_fossil" | "minecraft:buried_treasure")
            || matches!(name.as_str(), "minecraft:chest" | "minecraft:spawner" | "minecraft:iron_chain")
            || self.piece.kind == "minecraft:mineshaft" && name.ends_with("_log");
        if nowhere {
            return [0; 3];
        }
        // Every block of a column says where the column began.
        if let Some((last, same, began)) = self.column
            && same == state
            && at == [last[0], last[1] - 1, last[2]]
        {
            self.column = Some((at, state, began));
            return began;
        }
        let area = self.room.get().unwrap_or_else(|| self.piece.piece().placed_bounding_box());
        let saved = self.piece.piece().save().unwrap_or_default();
        let [x, y, z] = local(&area, part(&saved, "O"), at);
        let began = [x, y - i32::from(hung), z];
        self.column = Some((at, state, began));
        began
    }

    /// One block that code puts down. `None` if a changer takes it away.
    fn change(&mut self, at: At, state: BlockStateId, flags: i32) -> Option<BlockStateId> {
        if self.changers(at, flags).is_none_or(|(list, ..)| list.is_empty()) {
            return Some(state);
        }
        let inside = self.inside(at, state);
        let seed = self.world.seed().unwrap_or(0);
        let (list, corner, pivot) = self.changers(at, flags)?;
        // A limit on how many are changed is for whole buildings.
        let list: Vec<&Processor> = list.iter().filter(|one| !matches!(one, Processor::Capped(..))).collect();
        let resources = self.resources;
        let mut shown =
            ForPiece { world: &mut *self.world, live: self.live, dimension: &self.piece.dimension, chunk: self.chunk };
        let mut ground = Around::new(&mut shown, self.live);
        let full = |state: u32| resources.transforms.full_block(BlockStateId(state));
        let mut run = Run::new(&mut ground, Site { at: corner, pivot, seed }, &full);
        let drawn = [Drawn { at: inside, state: state.0, has_data: false, becomes: None }];
        let blocks = process(&list, &mut run, &drawn, &|_| at, &|_| true);
        blocks.into_iter().next().map(|(_, block)| BlockStateId(block.state))
    }

    fn kind_there(&mut self, at: At) -> Option<String> {
        let state = self.world.block(at).ok()?;
        kind_of(self.name(state))
    }

    /// The blocks of a file as they go into the world, as a file of their own. `None` if nothing is left of them.
    fn file(&mut self, list: &List, template: &StructureTemplate, at: At, pivot: At, settings: &PlaceSettings<'_>) -> Option<StructureTemplate> {
        let resources = self.resources;
        let drawing = self.live.structures_kept.drawing(resources, &template.location)?;
        let palette = Legacy::for_place(at).below(template.palettes().len() as i32) as usize;
        let seed = self.world.seed().unwrap_or(0);
        let mut shown =
            ForPiece { world: &mut *self.world, live: self.live, dimension: &self.piece.dimension, chunk: self.chunk };
        let mut ground = Around::new(&mut shown, self.live);
        let place = |one: At| {
            let one = StructureTemplate::transform(one, settings.mirror, settings.rotation, settings.pivot);
            ::core::array::from_fn(|n| one[n] + at[n])
        };
        let area = settings.bounding_box;
        let wanted = |at: At| area.is_none_or(|area| area.is_inside(at));
        let full = |state: u32| resources.transforms.full_block(BlockStateId(state));
        let list: Vec<&Processor> = list.iter().collect();
        let drawn = drawing.blocks(palette, resources);
        let blocks = process(&list, &mut Run::new(&mut ground, Site { at, pivot, seed }, &full), drawn, &place, &wanted);
        if blocks.is_empty() {
            return None;
        }
        let raw = &template.palettes()[palette];
        let raw: Vec<Option<&Compound>> = raw.blocks().map(|block| block.nbt).collect();
        let mut numbers: HashMap<u32, i32> = HashMap::new();
        let mut palette = Vec::new();
        let mut list = Vec::new();
        for (number, Block { at: [_, y, _], state, data }) in blocks {
            let index = *numbers.entry(state).or_insert_with(|| {
                let known = resources.registry.state(BlockStateId(state));
                let name = known.map_or("minecraft:air", |state| state.name.as_str());
                let properties = known.into_iter().flat_map(|state| &state.properties);
                let properties = properties.map(|(key, value)| (JavaString::from(key.as_str()), Tag::String(value.as_str().into())));
                palette.push(Tag::compound([
                    ("id", Tag::String(name.into())),
                    ("properties", Tag::Compound(properties.collect())),
                ]));
                palette.len() as i32 - 1
            });
            // Only the height can have changed. Upside down there is none.
            let from = [drawn[number].at[0], y - at[1], drawn[number].at[2]];
            let mut fields = vec![("pos", Tag::List(from.map(Tag::Int).into())), ("state", Tag::Int(index))];
            let kind = kind_of(resources.registry.state(BlockStateId(state)).map_or("", |state| state.name.as_str()));
            if let (Some(data), Some(kind)) = (data, kind) {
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
                nbt.insert("id".into(), Tag::String(kind.as_str().into()));
                fields.push(("nbt", Tag::Compound(nbt)));
            }
            list.push(Tag::compound(fields));
        }
        let file = Tag::compound([
            ("size", Tag::List(template.size.map(Tag::Int).into())),
            ("palette", Tag::List(palette)),
            ("blocks", Tag::List(list)),
        ]);
        Some(StructureTemplate::from_nbt(&file, resources.registry, &resources.transforms))
    }
}

impl PieceWorld for Shim<'_, '_> {
    fn block(&mut self, at: At) -> Result<BlockStateId> {
        let state = self.world.block(at)?;
        if !self.how.long.is_empty() && !self.after && self.is_long(at, state) {
            let saved = self.piece.piece().save().unwrap_or_default();
            return Ok(state_of(self.resources, if part(&saved, "MST") == 1 { "dark_oak_planks" } else { "oak_planks" }, &[]));
        }
        Ok(state)
    }
    fn set(&mut self, at: At, state: BlockStateId, flags: i32) -> Result<bool> {
        self.skip.set(false);
        let new = self.change(at, state, flags);
        let answer = match new {
            Some(new) => self.world.set(at, new, flags & !EXTRA)?,
            None => false,
        };
        if new != Some(state)
            && let Some(wanted) = kind_of(self.name(state))
            && matches!(wanted.as_str(), "minecraft:chest" | "minecraft:dispenser")
        {
            let there = self.kind_there(at);
            self.skip.set(!fits(&wanted, there.as_deref()));
        }
        Ok(answer)
    }
    fn fluid(&mut self, at: At) -> Result<FluidState> {
        // Asked after each block, but not in a column.
        self.column = None;
        self.world.fluid(at)
    }
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Result<i32> {
        self.world.height(kind, x, z)
    }
    fn min_y(&mut self) -> Result<i32> {
        self.world.min_y()
    }
    fn max_y(&mut self) -> Result<i32> {
        self.world.max_y()
    }
    fn block_entity(&mut self, at: At, mut nbt: Compound) -> Result<()> {
        if self.how.blocks.is_empty() && self.how.after.is_empty() {
            return self.world.block_entity(at, nbt);
        }
        let there = self.kind_there(at);
        if !fits(&text(&nbt, "id"), there.as_deref()) {
            return Ok(());
        }
        nbt.insert("id".into(), Tag::String(there.unwrap_or_default().as_str().into()));
        self.world.block_entity(at, nbt)
    }
    fn entity(&mut self, nbt: Compound) -> Result<()> {
        self.world.entity(nbt)
    }
    fn post_process(&mut self, at: At) -> Result<()> {
        self.world.post_process(at)
    }
    fn fluid_tick(&mut self, at: At, fluid: FluidKind, delay: i32) -> Result<()> {
        self.world.fluid_tick(at, fluid, delay)
    }
    fn seed(&mut self) -> Result<i64> {
        self.world.seed()
    }
    fn level_boolean(&mut self) -> Result<bool> {
        self.world.level_boolean()
    }
    fn level_float(&mut self) -> Result<f32> {
        self.world.level_float()
    }
    fn level_int(&mut self, bound: i32) -> Result<i32> {
        self.world.level_int(bound)
    }
    fn sea_level(&mut self) -> Result<i32> {
        self.world.sea_level()
    }
    fn face_full(&mut self, at: At, side: Direction) -> Result<bool> {
        self.world.face_full(at, side)
    }
    fn face_sturdy(&mut self, at: At, face: Direction) -> Result<bool> {
        self.world.face_sturdy(at, face)
    }
    fn center_sturdy(&mut self, at: At, face: Direction) -> Result<bool> {
        self.hung = self.piece.kind == "minecraft:mineshaft";
        self.world.center_sturdy(at, face)
    }
    fn biome(&mut self, at: At) -> Result<BiomeId> {
        self.world.biome(at)
    }
    fn place_template(
        &mut self,
        resources: &StructureResources,
        template: &StructureTemplate,
        at: At,
        reference: At,
        settings: &mut PlaceSettings<'_>,
        random: &mut dyn ProcessorRandom,
        flags: i32,
    ) -> Result<bool> {
        let how = self.how;
        let Some(list) = how.file.as_ref().filter(|_| !template.palettes().is_empty()) else {
            return self.world.place_template(resources, template, at, reference, settings, random, flags);
        };
        let creatures = !settings.ignore_entities && !template.entities.is_empty();
        if template.palettes()[0].blocks().len() == 0 && !creatures || template.size.iter().any(|size| *size < 1) {
            return Ok(false);
        }
        let new = self.file(list, template, at, reference, settings);
        settings.processors.clear();
        let mut new = match new {
            Some(new) => new,
            None if !creatures => return Ok(true),
            None => StructureTemplate::from_nbt(
                &Tag::compound([("size", Tag::List(template.size.map(Tag::Int).into()))]),
                resources.registry,
                &resources.transforms,
            ),
        };
        new.entities = template.entities.clone();
        self.world.place_template(resources, &new, at, reference, settings, random, flags)?;
        Ok(true)
    }
}
