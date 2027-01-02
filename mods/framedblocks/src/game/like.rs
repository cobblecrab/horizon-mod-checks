// What the game asks about a frame and a mod can't answer by itself, because it can't ask the same about the block inside:
// `crate::game::api_values::fnr_framedblocks_like`. The answers themselves are in `src/like.rs`.
use super::{TryIntoApi, TryIntoEngine, block_metadata_table};
use crate::game::{Game, GameLevel, LevelDimension};
use ::horizon_core::geometry::Direction;
use ::horizon_core::position::BlockPos;
use ::horizon_core::random::LegacyRandom;
use ::horizon_world::level::classes::Class;
use ::horizon_world::level::data::{BlockSet, state_flags};
use ::horizon_world::level::{BlockEntityNeighbors, LevelAccess, Ticks};
use ::horizon_world::registry::BlockStateId;
use ::mod_api::BlockState;
use ::mod_framedblocks::cut::Dir;
use ::mod_framedblocks::like::{self, There};

fn dir(side: Direction) -> Dir {
    match side {
        Direction::Down => Dir::Down,
        Direction::Up => Dir::Up,
        Direction::North => Dir::North,
        Direction::South => Dir::South,
        Direction::West => Dir::West,
        Direction::East => Dir::East,
    }
}

fn engine(state: BlockState) -> Option<BlockStateId> {
    state.try_into_engine(&()).ok()
}

/// The frame `state` at `pos`, as this side of the game knows it.
fn there(level: &GameLevel<'_>, state: BlockStateId, pos: BlockPos) -> Option<There> {
    let dimension = level.native_authoritative.then(|| level.dimension.key().id().to_string());
    There::new(block_metadata_table().ok()?, state.try_into_api().ok()?, dimension.as_deref(), [pos.x, pos.y, pos.z])
}

/// Whether `state` is one of the mod's blocks: most blocks aren't, and are asked about often.
fn ours(state: BlockStateId) -> bool {
    state.try_into_api().is_ok_and(|state| ::mod_framedblocks::states::number(state.block()).is_some())
}

/// How well it catches fire and how fast it burns.
pub fn fire(level: &GameLevel<'_>, state: BlockStateId, pos: BlockPos, face: Direction) -> Option<(i32, i32)> {
    if !ours(state) {
        return None;
    }
    let odds = |camo| engine(camo).map_or((0, 0), |camo| level.behaviours.fire_odds_read_only(level, camo, pos, face));
    let there = there(level, state, pos)?;
    let (takes, burns) = there.fire(odds);
    // Horizon says a fire goes out beside what fire can't spread to. The original asks that apart, and a double frame can hold
    // a fire that doesn't spread. How fast fire spreads is only asked from air, so from a fire this is always the other question.
    let holds = takes == 0 && on_fire(level, beside(pos, face)) && there.holds_fire(dir(face), |camo| odds(camo).0 > 0);
    Some((if holds { 1 } else { takes }, burns))
}

fn beside(pos: BlockPos, side: Direction) -> BlockPos {
    let [x, y, z] = side.normal();
    pos.offset(x, y, z)
}

fn on_fire(level: &GameLevel<'_>, pos: BlockPos) -> bool {
    level.behaviours.data(level.block_state(pos)).is(Class::BaseFire)
}

/// Whether a fire at `pos` holds on to a frame beside it that it can't spread to.
fn fire_stands(level: &GameLevel<'_>, pos: BlockPos) -> bool {
    Direction::ALL.into_iter().any(|side| {
        let at = beside(pos, side);
        let state = level.block_state(at);
        let face = side.opposite();
        let burns = |camo| engine(camo).is_some_and(|camo| level.behaviours.fire_odds_read_only(level, camo, at, face).0 > 0);
        ours(state) && there(level, state, at).is_some_and(|there| there.holds_fire(dir(face), burns))
    })
}

pub fn lava(level: &GameLevel<'_>, state: BlockStateId, pos: BlockPos, face: Direction) -> Option<bool> {
    if !ours(state) {
        return None;
    }
    let ignites = |camo| engine(camo).is_some_and(|camo| level.behaviours.facts(camo).flags & state_flags::IGNITED_BY_LAVA != 0);
    there(level, state, pos).map(|there| there.lava(dir(face), ignites))
}

/// Whether a fire on top of it never goes out.
pub fn feeds_fire(level: &GameLevel<'_>, state: BlockStateId, pos: BlockPos) -> Option<bool> {
    if !ours(state) {
        return None;
    }
    let there = there(level, state, pos)?;
    let feeds = |camo| engine(camo).zip(level.infiniburn()).is_some_and(|(camo, blocks)| blocks.contains(level.behaviours.block(camo)));
    Some(there.on_side(Dir::Up).is_some_and(feeds))
}

/// Whether `plant` can stand on top of it, as on the block inside.
pub fn grows(level: &GameLevel<'_>, plant: BlockStateId, state: BlockStateId, pos: BlockPos) -> bool {
    grows_on(level, plant, state, pos, Direction::Up)
}

fn grows_on(level: &GameLevel<'_>, plant: BlockStateId, state: BlockStateId, pos: BlockPos, side: Direction) -> bool {
    if !ours(state) || !level.behaviours.is_face_sturdy(state, side) {
        return false;
    }
    if there(level, state, pos).and_then(|there| there.soil(dir(side))).is_none() {
        return false;
    }
    let plant_pos = beside(pos, side);
    let soil = Soil { level, plant: plant_pos, random: LegacyRandom::new(0) };
    level.behaviours.can_survive_read(&soil, &Ticks::default(), plant_pos, plant)
}

/// Whether `plant` at `pos` stands on a frame, for the plants Horizon has a rule of its own for and never asks a mod about, and for fire.
pub fn stands(level: &GameLevel<'_>, plant: BlockStateId, pos: BlockPos) -> bool {
    let data = level.behaviours.data(plant);
    if data.is(Class::Fire) {
        return fire_stands(level, pos);
    }
    if data.is(Class::Cocoa) {
        let state = level.registry.state(plant);
        let Some(side) = state.and_then(|state| Direction::ALL.into_iter().find(|side| state.properties.get("facing").is_some_and(|to| to == dir(*side).name()))) else { return false };
        let at = beside(pos, side);
        return grows_on(level, plant, level.block_state(at), at, side.opposite());
    }
    let cactus = data.is(Class::Cactus);
    let asks = [Class::BigDripleaf, Class::SugarCane, Class::BambooSapling, Class::BambooStalk, Class::ChorusPlant, Class::ChorusFlower];
    if !cactus && !asks.into_iter().any(|class| data.is(class)) {
        return false;
    }
    let below = BlockPos::new(pos.x, pos.y - 1, pos.z);
    if !grows(level, plant, level.block_state(below), below) {
        return false;
    }
    // A cactus breaks on the frames beside it, whatever is in them.
    !cactus
        || [[1, 0], [-1, 0], [0, 1], [0, -1]].into_iter().all(|[x, z]| {
            let beside = level.block_state(BlockPos::new(pos.x + x, pos.y, pos.z + z));
            level.behaviours.facts(beside).flags & state_flags::SOLID == 0
        })
}

/// `CamoResolvingLevelReader`: a level in which the frames around a plant are the blocks inside them.
struct Soil<'l, 'w> {
    level: &'l GameLevel<'w>,
    plant: BlockPos,
    /// Asked for by the trait, and never used by what only looks.
    random: LegacyRandom,
}

impl BlockEntityNeighbors for Soil<'_, '_> {}

impl LevelAccess for Soil<'_, '_> {
    fn block_state(&self, pos: BlockPos) -> BlockStateId {
        let state = self.level.block_state(pos);
        if !ours(state) {
            return state;
        }
        let to = [self.plant.x - pos.x, self.plant.y - pos.y, self.plant.z - pos.z];
        let side = Direction::ALL.into_iter().find(|side| side.normal() == to);
        let camo = side
            .filter(|side| self.level.behaviours.is_face_sturdy(state, *side))
            .and_then(|side| engine(there(self.level, state, pos)?.on_side(dir(side))?));
        camo.unwrap_or(self.level.registry.default_state("minecraft:air").unwrap_or(BlockStateId(0)))
    }
    fn set_raw(&mut self, _: BlockPos, _: BlockStateId) -> Option<BlockStateId> {
        None
    }
    fn is_loaded(&self, pos: BlockPos) -> bool {
        self.level.is_loaded(pos)
    }
    fn min_y(&self) -> i32 {
        self.level.min_y()
    }
    fn max_y(&self) -> i32 {
        self.level.max_y()
    }
    fn random(&mut self) -> &mut LegacyRandom {
        &mut self.random
    }
    fn game_time(&self) -> i64 {
        self.level.game_time()
    }
    fn block_light(&self, pos: BlockPos) -> i32 {
        self.level.block_light(pos)
    }
    fn sky_light(&self, pos: BlockPos) -> i32 {
        self.level.sky_light(pos)
    }
    fn sky_darken(&self) -> i32 {
        self.level.sky_darken()
    }
    fn dimension(&self) -> LevelDimension {
        self.level.dimension()
    }
    fn infiniburn(&self) -> Option<&BlockSet> {
        self.level.infiniburn()
    }
    fn before_can_sustain_plant(&self, state: BlockStateId, ground: BlockStateId, pos: BlockPos, sustains: &mut Option<bool>) {
        self.level.before_can_sustain_plant(state, ground, pos, sustains);
    }
    fn before_may_place_on(&self, state: BlockStateId, ground: BlockStateId, pos: BlockPos, may: &mut Option<bool>) {
        self.level.before_may_place_on(state, ground, pos, may);
    }
}

/// The frame a player's game draws at `pos`, or without a window the one its server has.
fn seen(game: &Game<'_>, state: BlockStateId, pos: [i32; 3]) -> Option<There> {
    if !ours(state) {
        return None;
    }
    let (metadata, state) = (block_metadata_table().ok()?, state.try_into_api().ok()?);
    There::new(metadata, state, None, pos).or_else(|| There::new(metadata, state, Some(&game.dim.id().to_string()), pos))
}

/// The colour a beacon's beam gets.
pub fn beam(game: &Game<'_>, state: BlockStateId, pos: BlockPos) -> Option<Option<u32>> {
    let there = seen(game, state, [pos.x, pos.y, pos.z])?;
    let color = |camo| {
        let camo = engine(camo)?;
        // The camo's own colour, and what other mods say.
        game.beacon_color(camo, &game.res.facts().get(camo).name, [pos.x, pos.y, pos.z], [pos.x, pos.y - 1, pos.z])
    };
    Some(there.beam(color))
}

/// The boxes its crumbs come from: the game would take what it hides of its neighbours, which is nothing for a frame that light passes.
pub fn crumb_boxes(game: &Game<'_>, state: BlockStateId, pos: [i32; 3]) -> Option<Vec<[f64; 6]>> {
    Some(seen(game, state, pos)?.outline())
}

/// Whether the player can point at a frame that everybody walks through, because of what is in the hand.
pub fn pointed_at(state: BlockStateId, pos: [i32; 3]) -> bool {
    let there = || There::new(block_metadata_table().ok()?, state.try_into_api().ok()?, None, pos);
    ours(state) && there().is_some_and(|there| there.shows_for_tool())
}

/// What a crumb is of. For what a paint roller put on, with the frame's own state: someone who hears of it from here only gets a block, and
/// finds the rest out from that.
#[derive(Clone)]
pub struct Crumb {
    pub state: BlockStateId,
    what: like::Crumb,
}

impl Crumb {
    /// Its picture and colour.
    fn look(&self, game: &Game<'_>, pos: [i32; 3]) -> Option<(String, u32)> {
        match &self.what {
            like::Crumb::Of(_) => {
                let before = NOW.replace(Some(self.clone()));
                let look = game.particle_sprite(self.state, pos);
                NOW.set(before);
                look
            }
            like::Crumb::Cover(name) => {
                let (sprite, tint) = ::mod_framedblocks::overlays::crumb(name)?;
                Some((sprite, tint.map_or(like::BRIGHT | 0xFF_FFFF, |tint| colored(game, tint, pos))))
            }
            like::Crumb::Fluid(id) => {
                let (sprite, color, glows) = ::mod_framedblocks::fluid::crumb(id)?;
                let color = color.unwrap_or_else(|state| colored(game, state, pos));
                Some((sprite, if glows { like::GLOWS | color } else { color }))
            }
        }
    }
}

/// The colour `state` has at `pos`.
fn colored(game: &Game<'_>, state: BlockState, pos: [i32; 3]) -> u32 {
    engine(state).and_then(|state| game.block_tint_color(state, 0, pos)).map_or(0xFF_FFFF, |color| color & 0xFF_FFFF)
}

fn fly(game: &mut Game<'_>, at: [f64; 3], speed: [f64; 3], (sprite, color): (String, u32)) -> ::horizon_client::particles::Particle {
    let mut particle = ::horizon_client::particles::Particle::terrain(game.particles.random(), at, speed, sprite, color);
    if let Some((dark, glows)) = like::crumb_marked(color) {
        for (i, bit) in [16, 8, 0].into_iter().enumerate() {
            particle.rgba[i] = dark * (color >> bit & 255) as f32 / 255.0;
        }
        particle.set_full_bright(glows);
    }
    particle
}

/// `ParticleHelper.Client.addHitEffects`: a crumb of each half where it is hit, and at the same place one of what covers it, which is bigger
/// and faster.
pub fn hit(game: &mut Game<'_>, pos: [i32; 3], face: [i32; 3], state: BlockStateId) -> bool {
    let Some(crumbs) = crumbs(game, state, pos, true) else { return false };
    if game.settings.extras.hide_block_particles {
        return true;
    }
    let boxes = game.particle_shape(pos, state);
    let mut at = None;
    for crumb in crumbs {
        let covers = matches!(crumb.what, like::Crumb::Cover(_));
        if !covers {
            at = ::horizon_client::particles::breaking_position(game.particles.random(), pos, face, &boxes);
        }
        let Some((at, look)) = at.zip(crumb.look(game, pos)) else { continue };
        let mut particle = fly(game, at, [0.0; 3], look);
        if !covers {
            particle.set_power(0.2);
            particle.scale(0.6);
        }
        game.particles.push(particle);
    }
    true
}

/// The crumbs that fly when the frame at `pos` is hit or breaks (`off`), or when someone lands on it. `None`: it isn't a frame.
pub fn crumbs(game: &Game<'_>, state: BlockStateId, pos: [i32; 3], off: bool) -> Option<Vec<Crumb>> {
    let metadata = block_metadata_table().ok()?;
    let there = seen(game, state, pos)?;
    let all = if off { there.crumbs_off(metadata) } else { there.crumbs_on_top(metadata) };
    let one = |what: like::Crumb| {
        let state = if let like::Crumb::Of(camo) = what { engine(camo)? } else { state };
        Some(Crumb { state, what })
    };
    Some(all.into_iter().filter_map(one).collect())
}

::std::thread_local! {
    /// The crumb that is made now, when it isn't simply the one on top.
    static NOW: ::std::cell::RefCell<Option<Crumb>> = const { ::std::cell::RefCell::new(None) };
}

/// Does `work` once for each of `crumbs`, and what the game makes meanwhile is that one.
pub fn each_crumb(crumbs: Vec<Crumb>, mut work: impl FnMut(BlockStateId)) {
    for crumb in crumbs {
        let state = crumb.state;
        NOW.set(Some(crumb));
        work(state);
    }
    NOW.set(None);
}

pub fn making_crumbs() -> bool {
    NOW.with_borrow(Option::is_some)
}

/// The picture and colour of a frame's crumbs. An outer `None`: it isn't a frame.
pub fn crumb(game: &Game<'_>, state: BlockStateId, pos: [i32; 3]) -> Option<Option<(String, u32)>> {
    if !ours(state) {
        return None;
    }
    let now = NOW.with_borrow(Clone::clone);
    let crumb = now.or_else(|| crumbs(game, state, pos, false)?.first().cloned())?;
    // An empty one has crumbs of its own, which the game knows.
    if matches!(crumb.what, like::Crumb::Of(_)) && ours(crumb.state) {
        return None;
    }
    Some(crumb.look(game, pos))
}

/// A breaking frame's crumbs: over all its boxes together there are about as many as over one, unlike with the game's own blocks.
pub fn burst(game: &mut Game<'_>, pos: [i32; 3], state: BlockStateId) -> bool {
    let Some(crumbs) = crumbs(game, state, pos, true) else { return false };
    if game.settings.extras.hide_block_particles {
        return true;
    }
    let boxes = game.particle_shape(pos, state);
    for crumb in crumbs {
        let Some(look) = crumb.look(game, pos) else { continue };
        for b in &boxes {
            let size: [f64; 3] = ::std::array::from_fn(|i| (b[i + 3] - b[i]).min(1.0));
            let count = size.map(|size| ((size / 0.25 / boxes.len() as f64).ceil() as i32).max(2));
            for x in 0..count[0] {
                for y in 0..count[1] {
                    for z in 0..count[2] {
                        let off: [f64; 3] = ::std::array::from_fn(|i| (f64::from([x, y, z][i]) + 0.5) / f64::from(count[i]));
                        let at = ::std::array::from_fn(|i| f64::from(pos[i]) + off[i] * size[i] + b[i]);
                        let speed = off.map(|v| v - 0.5);
                        let particle = fly(game, at, speed, look.clone());
                        game.particles.push(particle);
                    }
                }
            }
        }
    }
    true
}
