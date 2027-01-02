// What the compass asks about the ground, answered from the game's own terrain generator. No chunk is made or loaded.
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use ::mod_explorerscompass::opened::Opened;
use ::mod_explorerscompass::question::{Answer, Question, Rights, World};
use ::mod_explorerscompass::search::{Chunk, Ground};
use ::mod_explorerscompass::structures::Dimension;
use horizon_client::items::ItemStack;
use horizon_client::save::SaveDir;
use horizon_client::vanillagen::VanillaTerrain;
use horizon_core::chunk_alias::LevelAlias;
use horizon_core::nbt::{JavaString, Tag};
use horizon_protocol::packets::play::{Serverbound, SetCreativeModeSlot};
use horizon_world::worldgen::decoration::DecorationSeeds;
use horizon_world::worldgen::generator::BiomeSearch;
use horizon_world::worldgen::structure::start::StructureStart;
use mod_api::LevelRef;

use super::super::{Dim, Game, Screen};

struct Land {
    terrain: Arc<VanillaTerrain>,
    seed: i64,
    save: Arc<SaveDir>,
    /// The same ground in a world with structures, when this one is without: the original still looks at every place in the rings.
    ringed: Option<Arc<VanillaTerrain>>,
}

impl Land {
    /// What a saved chunk says, which is all that counts there (`StructureCheck.tryLoadFromStorage`). The game itself also makes
    /// up what a data pack added since. None for a chunk that isn't saved.
    fn saved(&self, structures: &[String], chunk: Chunk) -> Option<Option<String>> {
        let starts = self.save.saved_starts(chunk[0], chunk[1])?;
        // Horizon saves some of its own starts without an `id`. They are there all the same (`starts_of` in its `old_world.rs`).
        let there = |name: &str| starts.get(&JavaString::from(name)).is_some_and(|start| text(start.get("id")).as_deref() != Some("INVALID"));
        Some(structures.iter().find(|name| there(name)).cloned())
    }
}

impl Ground for Land {
    fn seed(&self) -> i64 {
        self.seed
    }

    fn rings(&self, set: &str) -> Vec<Chunk> {
        let terrain = self.ringed.as_ref().unwrap_or(&self.terrain);
        terrain.ring_positions(set).unwrap_or_default().into_iter().map(|at| [at.x, at.z]).collect()
    }

    fn start(&self, structures: &[String], chunk: Chunk) -> Option<String> {
        if let Some(saved) = self.saved(structures, chunk) {
            return saved;
        }
        let starts = self.terrain.starts_at(chunk[0], chunk[1]);
        first(structures, &starts)
    }

    // `/locate` with radius 0 looks at the one chunk its set picked for this place, and says no much sooner than building the
    // structures there would.
    fn spread_start(&self, structures: &[String], chunk: Chunk) -> Option<String> {
        if let Some(saved) = self.saved(structures, chunk) {
            return saved;
        }
        let from = [chunk[0].wrapping_mul(16), 0, chunk[1].wrapping_mul(16)];
        self.terrain.locate(structures, from, 0)?;
        let starts = self.terrain.starts_at(chunk[0], chunk[1]);
        first(structures, &starts)
    }
}

fn first(structures: &[String], starts: &[Arc<StructureStart>]) -> Option<String> {
    structures.iter().find(|name| starts.iter().any(|start| start.name == **name)).cloned()
}

/// A level's terrain with structures, for a world that is made without (`make_streaming`, as `Game::open_level` calls it).
fn ringed(game: &Game<'_>, dim: Dim) -> Option<Arc<VanillaTerrain>> {
    let mut settings = game.level.world_gen_settings.clone()?;
    if !matches!(settings.get("generate_structures"), Some(Tag::Byte(0))) {
        return None;
    }
    let Tag::Compound(all) = &mut settings else { return None };
    all.insert("generate_structures".into(), Tag::Byte(1));
    let (generate, seed) = game.runtime_terrain(dim).map_or((None, game.level.seed), |(generate, seed)| (Some(generate), seed));
    let made = horizon_client::game::world_loading::make_streaming(
        &game.res,
        &game.pack,
        &game.options,
        &game.settings,
        &game.world_root,
        dim,
        game.level_shapes.get(dim.id()),
        DecorationSeeds::salted(seed, game.levels.feature_seed_salt()),
        game.levels.structure_seed_salt(),
        &game.level.enabled_features,
        Arc::clone(game.world_biomes.as_ref().unwrap_or(game.res.biomes())),
        horizon_client::game::world_loading::LevelSource::Additional(generate.as_ref()),
        Some(&game.save),
        &LevelAlias::NONE,
        Some(&settings),
        None,
    );
    match made {
        Ok((_, _, terrain, _)) => terrain,
        Err(error) => {
            { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[explorerscompass] couldn't find the rings of {}: {error}", dim.id()); }
            None
        }
    }
}

/// A level's save.
fn save(game: &Game<'_>, dim: Dim) -> Option<Arc<SaveDir>> {
    if dim.id() == game.dim.id() {
        return Some(game.save.clone());
    }
    match game.levels.parked_of(dim.id()) {
        Some(level) => Some(level.save.clone()),
        None => game.open_level(dim).ok().map(|level| level.save),
    }
}

/// A level's terrain. None for one without.
fn terrain(game: &Game<'_>, id: &str) -> Option<Arc<VanillaTerrain>> {
    if id == game.dim.id() {
        return game.end.locator();
    }
    if game.levels.parked_of(id).is_some() {
        return game.levels.parked_locator_of(id);
    }
    // Not open. This reads what makes it, and closes it again.
    match game.open_level(Dim::from_id(id)) {
        Ok(level) => level.locator,
        Err(error) => {
            { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[explorerscompass] couldn't open {id}: {error}"); }
            None
        }
    }
}

/// `BiomeSource.possibleBiomes`.
fn biomes(terrain: &VanillaTerrain) -> BTreeSet<String> {
    let biomes = RefCell::new(BTreeSet::new());
    // It is asked of every biome there can be, before any place is looked at. With none allowed it ends there.
    let allowed = |biome: &str| {
        biomes.borrow_mut().insert(biome.to_owned());
        false
    };
    let search = BiomeSearch { allowed: &allowed, origin: [0; 3], radius: 1, horizontal: 64, vertical: 64, min_y: 0, max_y: 1 };
    terrain.find_closest_biome(&search);
    biomes.into_inner()
}

fn text(tag: Option<&Tag>) -> Option<String> {
    match tag? {
        Tag::String(text) => Some(text.to_string_lossy().into()),
        _ => None,
    }
}

/// The one biome of a superflat Overworld, and the sets it is limited to.
fn flat(game: &Game<'_>) -> Option<(String, Option<HashSet<String>>)> {
    let settings = game.level.world_gen_settings.as_ref()?;
    let generator = settings.get("dimensions")?.get("minecraft:overworld")?.get("generator")?;
    if text(generator.get("type"))?.trim_start_matches("minecraft:") != "flat" {
        return None;
    }
    let settings = generator.get("settings")?;
    let biome = text(settings.get("biome")).unwrap_or_else(|| "minecraft:plains".into());
    let full = |id: String| if id.contains(':') { id } else { format!("minecraft:{id}") };
    let only = match settings.get("structure_overrides") {
        Some(Tag::List(sets)) => Some(sets.iter().filter_map(|set| text(Some(set))).map(full).collect()),
        Some(Tag::String(set)) => {
            let set: String = set.to_string_lossy().into();
            Some(match set.strip_prefix('#') {
                Some(tag) => game.tag_entries("worldgen/structure_set", &full(tag.to_owned())).into_iter().collect(),
                None => HashSet::from([full(set)]),
            })
        }
        _ => None,
    };
    Some((full(biome), only))
}

fn world(game: &Game<'_>, tags: Vec<String>) -> World {
    let flat = flat(game);
    let mut world = World { only: flat.as_ref().and_then(|(_, only)| only.clone()), ..World::default() };
    let mut data = None;
    for dim in Dim::all() {
        let terrain = terrain(game, dim.id());
        let biomes = match (&terrain, &flat) {
            (_, Some((biome, _))) if dim == Dim::Overworld => BTreeSet::from([biome.clone()]),
            (Some(terrain), _) => biomes(terrain),
            (None, _) => BTreeSet::new(),
        };
        data = data.or_else(|| terrain.map(|terrain| terrain.generator_data().clone()));
        world.dimensions.push(Dimension { id: dim.id().to_owned(), biomes });
    }
    if let Some(data) = data {
        let ids = |registry: &str| {
            let ids = data.registry_ids(registry)?;
            Some(ids.into_iter().map(str::to_owned).collect::<HashSet<_>>())
        };
        world.structures = ids("minecraft:worldgen/structure");
        world.sets = ids("minecraft:worldgen/structure_set");
        world.tags = tags.into_iter().map(|tag| {
            let biomes = data.registry_tag_members("minecraft:worldgen/biome", &tag).unwrap_or_default().to_vec();
            (tag, biomes)
        }).collect::<HashMap<_, _>>();
    }
    world
}

pub(in crate::game) fn answer(game: &Game<'_>, level: LevelRef, question: Question) -> Answer {
    match question {
        Question::World(tags) => Answer::World(world(game, tags)),
        Question::Ground(rings) => {
            let id = level.dimension_id();
            let seed = game.runtime_terrain(Dim::from_id(id)).map_or(game.level.seed, |(_, seed)| seed);
            let dim = Dim::from_id(id);
            let land = || {
                let (terrain, save) = (terrain(game, id)?, save(game, dim)?);
                Some(Arc::new(Land { terrain, seed, save, ringed: if rings { ringed(game, dim) } else { None } }) as Arc<dyn Ground>)
            };
            Answer::Ground(land())
        }
        Question::Hidden => {
            let hidden = game.tag_entries("worldgen/structure", "c:hidden_from_locator_selection");
            Answer::Hidden(hidden.into_iter().collect())
        }
        Question::Rights(player) => {
            let cheats = !game.is_dedicated_server() && game.allow_commands();
            // `PlayerList.getOps`, where an entry can have level 0 too.
            let listed = game
                .lan
                .as_ref()
                .is_some_and(|lan| lan.hub.singleplayer_owner != Some(player) && lan.hub.ops.contains_key(&player));
            Answer::Rights(Rights { cheats, operator: listed || game.operator_level(player).is_some_and(|level| level > 0) })
        }
    }
}

thread_local! {
    static OPENED: RefCell<Opened<(i32, String), ItemStack>> = const { RefCell::new(Opened::new()) };
}

/// Every frame, in the window: a creative inventory that opens sends the compasses back, see `opened`. Horizon's own sends nothing then.
pub(in crate::game) fn creative_inventory(game: &Game<'_>) {
    let open = game.screen == Screen::Creative;
    if !OPENED.with_borrow_mut(|opened| opened.turned(open)) {
        return;
    }
    let Some(whose) = game.remote.as_ref().map(|remote| (remote.entity_id, remote.level.to_string())) else {
        return;
    };
    let changed = OPENED.with_borrow_mut(|opened| opened.look(whose, game.creative_stacks()));
    for (slot, stack) in changed.into_iter().filter(|(_, stack)| open && &*stack.item == "explorerscompass:explorerscompass") {
        let item = game.to_network(&Some(stack));
        game.send_play(Serverbound::SetCreativeModeSlot(SetCreativeModeSlot { slot, item }));
    }
}
