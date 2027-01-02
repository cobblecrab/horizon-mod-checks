// SPDX-License-Identifier: LGPL-3.0-or-later
// Structures that this mod starts itself, because the original changes how one is picked: `fnr_litho_kinds`. What the
// game does for them is written after Horizon's own crates/horizon-world/src/worldgen/structure/{ruined_portal,
// nether_fossil,simple,start}.rs (build 0342a42, by the Horizon Team and its contributors) and keeps their licence.
use ::horizon_core::bounding_box::BoundingBox;
use ::horizon_core::geometry::Direction;
use ::horizon_core::nbt::{Compound, JavaString, Tag};
use ::horizon_core::position::{BlockPos, ChunkPos};
use ::horizon_core::random::{LegacyRandom, PositionalRandom, RandomSource, WorldgenRandom};
use ::horizon_world::heightmap::HeightmapType;
use ::horizon_world::registry::BlockStateId;
use ::horizon_world::worldgen::height_provider::HeightProvider;
use ::horizon_world::worldgen::structure::legacy::{
    HORIZONTAL, LegacyPiece, PieceContext, Result, TemplateHandler, TemplatePiece, direction_name, offset, opposite,
};
use ::horizon_world::worldgen::structure::processor::ProcessorList;
use ::horizon_world::worldgen::structure::start::StartContext;
use ::horizon_world::worldgen::structure::{Mirror, Rotation, StructureResources};
use ::mod_lithostitched::json::full;
use ::mod_lithostitched::land::At;
use ::mod_lithostitched::serde_json::Value;
use ::std::sync::Arc;

use super::fnr_litho_changed::{EXTRA, part, text};
use super::fnr_litho_engine::Live;
use super::fnr_litho_mansion as mansion;

type Outcome<T> = ::core::result::Result<T, String>;
type Random = WorldgenRandom<LegacyRandom>;
type Pieces = Vec<Box<dyn LegacyPiece>>;

/// One of `RuinedPortalStructure.Setup`.
struct Setup {
    placement: String,
    air_pocket: f32,
    mossiness: f32,
    overgrown: bool,
    vines: bool,
    can_be_cold: bool,
    blackstone: bool,
    weight: f32,
}

/// A kind of structure that this mod starts.
pub enum Own {
    Portal(Vec<Setup>),
    Ship { beached: bool },
    Fossil(HeightProvider),
    Mansion,
}

fn below(random: &mut Random, bound: i32) -> i32 {
    random.next_int_bound(bound).unwrap_or(0)
}

fn between(random: &mut Random, low: i32, high: i32) -> i32 {
    below(random, high - low + 1) + low
}

fn within(random: &mut Random, low: i32, high: i32) -> i32 {
    if low < high { between(random, low, high) } else { high }
}

/// `TemplateLists.getRandom`.
fn pick(live: &Live, list: &str, random: &mut dyn FnMut(i32) -> i32) -> String {
    match live.structures_kept.templates_of(live, list) {
        Some(names) => names[random(names.len() as i32) as usize].clone(),
        None => "minecraft:empty".into(),
    }
}

fn from_list(live: &Live, list: &str, random: &mut Random) -> String {
    pick(live, list, &mut |bound| below(random, bound))
}

fn piece(kind: &'static str, resources: &StructureResources, name: &str, at: At, turn: Rotation, mirror: Mirror) -> Option<TemplatePiece> {
    let template = resources.template(name)?;
    let (pivot, handler) = match kind {
        "minecraft:rupo" => ([template.size[0] / 2, 0, template.size[2] / 2], TemplateHandler::Plain),
        "minecraft:shipwreck" => ([4, 0, 15], TemplateHandler::Shipwreck { beached: false }),
        "minecraft:wmp" => ([0; 3], TemplateHandler::Mansion),
        _ => ([0; 3], TemplateHandler::Plain),
    };
    // What the game does to the blocks is in this mod's own list.
    let nothing = Arc::new(ProcessorList::default());
    Some(TemplatePiece::new(kind, name, template, at, turn, mirror, pivot, nothing, true, Vec::new(), handler))
}

impl Own {
    pub fn read(kind: &str, value: &Value) -> Outcome<Option<Self>> {
        Ok(match kind {
            "minecraft:ruined_portal" => {
                let setup = |one: &Value| {
                    let number = |key: &str| one[key].as_f64().unwrap_or(0.0) as f32;
                    Setup {
                        placement: one["placement"].as_str().unwrap_or("on_land_surface").to_owned(),
                        air_pocket: number("air_pocket_probability"),
                        mossiness: number("mossiness"),
                        overgrown: one["overgrown"] == true,
                        vines: one["vines"] == true,
                        can_be_cold: one["can_be_cold"] == true,
                        blackstone: one["replace_with_blackstone"] == true,
                        weight: number("weight"),
                    }
                };
                Some(Self::Portal(value["setups"].as_array().into_iter().flatten().map(setup).collect()))
            }
            "minecraft:shipwreck" => Some(Self::Ship { beached: value["is_beached"] == true }),
            "minecraft:nether_fossil" => {
                let height = HeightProvider::from_json(&value["height"].to_string());
                Some(Self::Fossil(height.map_err(|error| format!("{error:?}"))?))
            }
            "minecraft:woodland_mansion" => Some(Self::Mansion),
            _ => None,
        })
    }

    /// `Structure.findGenerationPoint` and the pieces that belong to it.
    pub fn start(
        &self,
        live: &Live,
        context: &mut dyn StartContext,
        resources: &StructureResources,
        chunk: ChunkPos,
        random: &mut Random,
    ) -> Option<(At, Pieces)> {
        match self {
            Self::Portal(setups) => portal(live, context, resources, chunk, random, setups),
            Self::Ship { beached } => ship(live, context, resources, chunk, random, *beached),
            Self::Fossil(height) => fossil(live, context, resources, chunk, random, height),
            Self::Mansion => manor(live, context, resources, chunk, random),
        }
    }
}

fn portal(
    live: &Live,
    context: &mut dyn StartContext,
    resources: &StructureResources,
    chunk: ChunkPos,
    random: &mut Random,
    setups: &[Setup],
) -> Option<(At, Pieces)> {
    let setup = if setups.len() > 1 {
        let total: f32 = setups.iter().map(|one| one.weight).sum();
        let mut left = random.next_float();
        setups.iter().find(|one| {
            left -= one.weight / total;
            left < 0.0
        })?
    } else {
        setups.first()?
    };
    let air_pocket = match setup.air_pocket {
        0.0 => false,
        1.0 => true,
        chance => random.next_float() < chance,
    };
    // The game draws its own number for the name, and the original draws another one from its list.
    let (count, list, name) = match random.next_float() < 0.05 {
        true => (3, "lithostitched:ruined_portal/giant", "giant_portal"),
        false => (10, "lithostitched:ruined_portal/standard", "portal"),
    };
    let number = below(random, count) + 1;
    let name = match live.made.world.breaks_parity {
        true => from_list(live, list, random),
        false => format!("minecraft:ruined_portal/{name}_{number}"),
    };
    let turn = Rotation::random(random);
    let mirror = if random.next_float() < 0.5 { Mirror::None } else { Mirror::FrontBack };
    let mut piece = piece("minecraft:rupo", resources, &name, [chunk.x * 16, 0, chunk.z * 16], turn, mirror)?;
    let area = piece.bounding_box;
    let (center, high) = (area.center(), area.span()[1]);
    let kind = heights(&setup.placement);
    let surface = context.base_height(center[0], center[2], kind) - 1;
    let lowest = context.min_y() + 15;
    let mut y = match setup.placement.as_str() {
        "in_nether" => match () {
            () if air_pocket => between(random, 32, 100),
            () if random.next_float() < 0.5 => between(random, 27, 29),
            () => between(random, 29, 100),
        },
        "in_mountain" => within(random, 70, surface - high),
        "underground" => within(random, lowest, surface - high),
        "partly_buried" => surface - high + between(random, 2, 8),
        _ => surface,
    };
    let (low, up) = (area.min, area.max);
    let corners = [[low[0], low[2]], [up[0], low[2]], [low[0], up[2]], [up[0], up[2]]];
    let columns = corners.map(|[x, z]| context.base_column(x, z, kind));
    let bottom = context.min_y();
    let solid = |y: i32| columns.iter().filter(|column| column.get((y - bottom) as usize) == Some(&true)).count();
    while y > lowest && solid(y) < 3 {
        y -= 1;
    }
    let at = [chunk.x * 16, y, chunk.z * 16];
    let cold = setup.can_be_cold && {
        let biome = context.noise_biome(at.map(|part| part >> 2));
        context.cold_enough_to_snow(biome, at)
    };
    piece.position = at;
    piece.bounding_box = piece.template.bounding_box(at, turn, piece.pivot, mirror);
    let flag = |yes: bool| Tag::Byte(i8::from(yes));
    let properties = Tag::compound([
        ("cold", flag(cold)),
        ("mossiness", Tag::Float(setup.mossiness.to_bits())),
        ("air_pocket", flag(air_pocket)),
        ("overgrown", flag(setup.overgrown)),
        ("vines", flag(setup.vines)),
        ("replace_with_blackstone", flag(setup.blackstone)),
    ]);
    let placement = setup.placement.clone();
    Some((at, vec![Box::new(Portal::new(live, piece, placement, cold, setup.overgrown, setup.vines, properties))]))
}

fn heights(placement: &str) -> HeightmapType {
    if placement == "on_ocean_floor" { HeightmapType::OceanFloorWg } else { HeightmapType::WorldSurfaceWg }
}

fn corners(context: &mut dyn StartContext, x: i32, wide: i32, z: i32, deep: i32) -> [i32; 4] {
    let corners = [[x, z], [x, z + deep], [x + wide, z], [x + wide, z + deep]];
    corners.map(|[x, z]| context.base_height(x, z, HeightmapType::WorldSurfaceWg) - 1)
}

fn ship(
    live: &Live,
    context: &mut dyn StartContext,
    resources: &StructureResources,
    chunk: ChunkPos,
    random: &mut Random,
    beached: bool,
) -> Option<(At, Pieces)> {
    let kind = if beached { HeightmapType::WorldSurfaceWg } else { HeightmapType::OceanFloorWg };
    let (x, z) = (chunk.x * 16 + 8, chunk.z * 16 + 8);
    let at = [x, context.base_height(x, z, kind) - 1, z];
    let turn = Rotation::random(random);
    let list = if beached { "lithostitched:shipwreck/beached" } else { "lithostitched:shipwreck/ocean" };
    let name = from_list(live, list, random);
    let mut piece = piece("minecraft:shipwreck", resources, &name, [chunk.x * 16, 90, chunk.z * 16], turn, Mirror::None)?;
    piece.handler = TemplateHandler::Shipwreck { beached };
    let size = piece.template.size;
    if size[0] > 32 || size[1] > 32 {
        let area = piece.bounding_box;
        let [wide, _, deep] = area.span();
        let heights = corners(context, area.min[0], wide, area.min[2], deep);
        let height = match beached {
            true => heights.into_iter().min().unwrap_or(0) - size[1] / 2 - below(random, 3),
            false => heights.iter().sum::<i32>() / 4,
        };
        *super::fnr_litho_engine::lock(&piece.state) = Some(height);
    }
    Some((at, vec![Box::new(piece)]))
}

fn fossil(
    live: &Live,
    context: &mut dyn StartContext,
    resources: &StructureResources,
    chunk: ChunkPos,
    random: &mut Random,
    height: &HeightProvider,
) -> Option<(At, Pieces)> {
    let (x, z) = (chunk.x * 16 + below(random, 16), chunk.z * 16 + below(random, 16));
    let (sea, y) = (context.sea_level(), height.sample(random, context.generation()).ok()?);
    let [surface, floor] = [HeightmapType::WorldSurfaceWg, HeightmapType::OceanFloorWg].map(|kind| context.base_column(x, z, kind));
    let y = ::horizon_world::worldgen::structure::nether_fossil::find_floor(&surface, &floor, context.min_y(), y, sea)?;
    let turn = Rotation::random(random);
    let name = match live.made.world.breaks_parity {
        true => from_list(live, "lithostitched:nether_fossil", random),
        false => format!("minecraft:nether_fossils/fossil_{}", below(random, 14) + 1),
    };
    let at = [x, y, z];
    Some((at, vec![Box::new(Fossil(piece("minecraft:nefos", resources, &name, at, turn, Mirror::None)?))]))
}

fn manor(
    live: &Live,
    context: &mut dyn StartContext,
    resources: &StructureResources,
    chunk: ChunkPos,
    random: &mut Random,
) -> Option<(At, Pieces)> {
    let (x, z) = (chunk.x * 16 + 7, chunk.z * 16 + 7);
    let turn = Rotation::random(random);
    let (wide, deep) = match turn {
        Rotation::None => (5, 5),
        Rotation::Clockwise90 => (-5, 5),
        Rotation::Clockwise180 => (-5, -5),
        Rotation::Counterclockwise90 => (5, -5),
    };
    let y = corners(context, x, wide, z, deep).into_iter().min().unwrap_or(0);
    if y < 60 {
        return None;
    }
    let floors = ["first_floor", "second_floor", "third_floor"];
    let rooms = |floor: usize, kind: &str, random: &mut dyn FnMut(i32) -> i32| {
        let kind = match kind {
            "1x1s" => "1x1_secret",
            "side" => "1x2_side",
            "front" => "1x2_front",
            "1x2s" => "1x2_secret",
            "2x2s" => "2x2_secret",
            kind => kind,
        };
        pick(live, &format!("lithostitched:woodland_mansion/{}/{kind}", floors[floor.min(2)]), random)
    };
    let at = [x, y, z];
    let pieces = mansion::plan(at, turn, random, &rooms).into_iter().map(|one| {
        let name = if one.name.contains(':') { full(&one.name) } else { format!("minecraft:woodland_mansion/{}", one.name) };
        Some(Box::new(piece("minecraft:wmp", resources, &name, one.position, one.rotation, one.mirror)?) as Box<dyn LegacyPiece>)
    });
    Some((at, pieces.collect::<Option<_>>()?))
}

/// One of these pieces, out of a saved world. `None` for any other.
pub fn load(live: &Live, resources: &StructureResources, saved: &Compound) -> Option<Box<dyn LegacyPiece>> {
    let kind = match text(saved, "id").as_str() {
        "minecraft:rupo" => "minecraft:rupo",
        "minecraft:shipwreck" => "minecraft:shipwreck",
        "minecraft:nefos" => "minecraft:nefos",
        "minecraft:wmp" => "minecraft:wmp",
        _ => return None,
    };
    let name = match text(saved, "Template") {
        name if kind == "minecraft:wmp" && !name.contains(':') => format!("minecraft:woodland_mansion/{name}"),
        name => full(&name),
    };
    let turn = text(saved, if kind == "minecraft:rupo" { "Rotation" } else { "Rot" });
    let turn = Rotation::ALL.into_iter().find(|one| one.saved_name() == turn)?;
    let mirror = text(saved, if kind == "minecraft:rupo" { "Mirror" } else { "Mi" });
    let mirror = [Mirror::None, Mirror::LeftRight, Mirror::FrontBack].into_iter().find(|one| one.saved_name() == mirror);
    let at = ["TPX", "TPY", "TPZ"].map(|key| part(saved, key));
    let mut piece = piece(kind, resources, &name, at, turn, mirror.unwrap_or(Mirror::None))?;
    Some(match kind {
        "minecraft:rupo" => {
            let properties = saved.get(&JavaString::from("Properties"))?.clone();
            let flag = |key: &str| matches!(properties.get(key), Some(Tag::Byte(yes)) if *yes != 0);
            let (cold, overgrown, vines) = (flag("cold"), flag("overgrown"), flag("vines"));
            Box::new(Portal::new(live, piece, text(saved, "VerticalPlacement"), cold, overgrown, vines, properties))
        }
        "minecraft:shipwreck" => {
            piece.handler = TemplateHandler::Shipwreck { beached: part(saved, "isBeached") != 0 };
            if part(saved, "height_adjusted") != 0 {
                *super::fnr_litho_engine::lock(&piece.state) = Some(at[1]);
            }
            Box::new(piece)
        }
        "minecraft:nefos" => Box::new(Fossil(piece)),
        _ => Box::new(piece),
    })
}

/// `NetherFossilPiece`.
#[derive(Debug)]
struct Fossil(TemplatePiece);

impl LegacyPiece for Fossil {
    fn bounding_box(&self) -> BoundingBox {
        self.0.bounding_box
    }
    fn type_name(&self) -> &'static str {
        self.0.type_name
    }
    fn save(&self) -> Option<Compound> {
        Some(self.0.saved())
    }
    fn post_process(&self, context: &mut PieceContext<'_>) -> Result<()> {
        let (area, before) = (self.0.bounding_box, context.chunk_box);
        context.chunk_box.encapsulate(&area);
        let answer = self.0.place_at(context, self.0.position, &[]).and_then(|_| ghast(context, area));
        context.chunk_box = before;
        answer
    }
}

/// `placeDriedGhast`.
fn ghast(context: &mut PieceContext<'_>, area: BoundingBox) -> Result<()> {
    let [x, y, z] = area.center();
    let mut random = LegacyRandom::new(context.world.seed()?).fork_positional().at(BlockPos::new(x, y, z));
    if random.next_float() >= 0.5 {
        return Ok(());
    }
    let [wide, _, deep] = area.span();
    let x = area.min[0] + random.next_int_bound(wide).unwrap_or(0);
    let z = area.min[2] + random.next_int_bound(deep).unwrap_or(0);
    let at = [x, area.min[1], z];
    let there = context.world.block(at)?;
    if context.is_air(there) && context.chunk_box.is_inside(at) {
        let state = context.state("dried_ghast");
        let state = context.resources.transforms.rotate(state, Rotation::random(&mut random));
        context.world.set(at, state, 2)?;
    }
    Ok(())
}

/// `RuinedPortalPiece`.
#[derive(Debug)]
struct Portal {
    piece: TemplatePiece,
    placement: String,
    cold: bool,
    overgrown: bool,
    vines: bool,
    /// As they are saved.
    properties: Tag,
    /// The blocks that leaves can lie on, besides netherrack.
    leafy: Vec<String>,
    kept: Vec<String>,
}

const NETHERRACK_BY_DISTANCE: [f32; 14] = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.9, 0.9, 0.8, 0.7, 0.6, 0.4, 0.2];

impl Portal {
    fn new(live: &Live, piece: TemplatePiece, placement: String, cold: bool, overgrown: bool, vines: bool, properties: Tag) -> Self {
        let tag = |name: &str| live.made.world.tag("block", name);
        let leafy = tag("lithostitched:supports_ruined_portal_leaves");
        let kept = tag("minecraft:features_cannot_replace");
        Self { piece, placement, cold, overgrown, vines, properties, leafy, kept }
    }

    fn set(&self, context: &mut PieceContext<'_>, at: At, state: BlockStateId) -> Result<()> {
        context.world.set(at, state, 3 | EXTRA).map(|_| ())
    }

    fn can_replace(&self, context: &mut PieceContext<'_>, at: At) -> Result<bool> {
        let state = context.world.block(at)?;
        let name = context.name(state);
        Ok(name != "minecraft:air"
            && name != "minecraft:obsidian"
            && !self.kept.iter().any(|kept| kept == name)
            && (self.placement == "in_nether" || name != "minecraft:lava"))
    }

    fn netherrack(&self, context: &mut PieceContext<'_>, at: At) -> Result<()> {
        if self.can_replace(context, at)? {
            let hot = !self.cold && context.random.float() < 0.07;
            let state = context.state(if hot { "magma_block" } else { "netherrack" });
            self.set(context, at, state)?;
        }
        Ok(())
    }

    fn drip(&self, context: &mut PieceContext<'_>, mut at: At) -> Result<()> {
        self.netherrack(context, at)?;
        let mut left = 8;
        while left > 0 && context.random.float() < 0.5 {
            at[1] -= 1;
            left -= 1;
            self.netherrack(context, at)?;
        }
        Ok(())
    }

    fn leaves(&self, context: &mut PieceContext<'_>, at: At) -> Result<()> {
        if context.random.float() >= 0.5 {
            return Ok(());
        }
        let state = context.world.block(at)?;
        let name = context.name(state);
        if name != "minecraft:netherrack" && !self.leafy.iter().any(|leafy| leafy == name) {
            return Ok(());
        }
        let above = offset(at, Direction::Up, 1);
        let there = context.world.block(above)?;
        if context.is_air(there) {
            let leaves = context.state_with("jungle_leaves", &[("persistent", "true")]);
            self.set(context, above, leaves)?;
        }
        Ok(())
    }

    fn vine(&self, context: &mut PieceContext<'_>, at: At) -> Result<()> {
        let state = context.world.block(at)?;
        if context.is_air(state) || context.name(state) == "minecraft:vine" {
            return Ok(());
        }
        let side = HORIZONTAL[context.random.int(4) as usize];
        let next = offset(at, side, 1);
        let there = context.world.block(next)?;
        if context.is_air(there) && context.world.face_full(at, side)? {
            let vine = context.state_with("vine", &[(direction_name(opposite(side)), "true")]);
            self.set(context, next, vine)?;
        }
        Ok(())
    }

    /// `spreadNetherrack`.
    fn spread(&self, context: &mut PieceContext<'_>) -> Result<()> {
        let area = self.piece.bounding_box;
        let follows = matches!(self.placement.as_str(), "on_land_surface" | "on_ocean_floor");
        let ([x, _, z], [wide, _, deep]) = (area.center(), area.span());
        let far = NETHERRACK_BY_DISTANCE.len() as i32;
        let more = context.random.int((8 - (wide + deep) / 2 / 2).max(1));
        for at_x in x - far..=x + far {
            for at_z in z - far..=z + far {
                let distance = ((at_x - x).abs() + (at_z - z).abs() + more).max(0);
                if distance >= far || context.random.double() >= f64::from(NETHERRACK_BY_DISTANCE[distance as usize]) {
                    continue;
                }
                let surface = context.world.height(heights(&self.placement), at_x, at_z)? - 1;
                let y = if follows { surface } else { area.min[1].min(surface) };
                let at = [at_x, y, at_z];
                if (y - area.min[1]).abs() <= 3 && self.can_replace(context, at)? {
                    self.netherrack(context, at)?;
                    if self.overgrown {
                        self.leaves(context, at)?;
                    }
                    self.drip(context, [at_x, y - 1, at_z])?;
                }
            }
        }
        Ok(())
    }
}

impl LegacyPiece for Portal {
    fn bounding_box(&self) -> BoundingBox {
        self.piece.bounding_box
    }
    fn type_name(&self) -> &'static str {
        self.piece.type_name
    }
    fn save(&self) -> Option<Compound> {
        let mut saved = self.piece.saved();
        let turn = saved.remove(&JavaString::from("Rot"))?;
        for (key, value) in [
            ("Rotation", turn),
            ("Mirror", Tag::String(self.piece.mirror.saved_name().into())),
            ("VerticalPlacement", Tag::String(self.placement.as_str().into())),
            ("Properties", self.properties.clone()),
        ] {
            saved.insert(key.into(), value);
        }
        Some(saved)
    }
    fn post_process(&self, context: &mut PieceContext<'_>) -> Result<()> {
        let area = self.piece.bounding_box;
        if !context.chunk_box.is_inside(area.center()) {
            return Ok(());
        }
        context.chunk_box.encapsulate(&area);
        self.piece.place_at(context, self.piece.position, &[])?;
        self.spread(context)?;
        let ([x0, y0, z0], [x1, y1, z1]) = (area.min, area.max);
        for x in x0 + 1..x1 {
            for z in z0 + 1..z1 {
                if context.is_block([x, y0, z], "minecraft:netherrack")? {
                    self.drip(context, [x, y0 - 1, z])?;
                }
            }
        }
        if !self.vines && !self.overgrown {
            return Ok(());
        }
        for z in z0..=z1 {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    if self.vines {
                        self.vine(context, [x, y, z])?;
                    }
                    if self.overgrown {
                        self.leaves(context, [x, y, z])?;
                    }
                }
            }
        }
        Ok(())
    }
}
