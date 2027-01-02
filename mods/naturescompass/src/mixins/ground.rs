// What the compass asks about the ground, answered from the game's own terrain generator. No chunk is made or loaded.
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use ::mod_naturescompass::ground::{Answer, Biomes, Ground, Question, Rights, kept_dimensions};
use ::mod_naturescompass::opened::Opened;
use horizon_client::items::ItemStack;
use horizon_client::vanillagen::VanillaTerrain;
use horizon_core::nbt::Tag;
use horizon_protocol::packets::play::{Serverbound, SetCreativeModeSlot};
use horizon_world::worldgen::generator::BiomeSearch;
use mod_api::LevelRef;

use super::super::{Dim, Game, Screen};

/// `BiomeSource`.
#[derive(Clone)]
enum Source {
    Terrain(Arc<VanillaTerrain>),
    /// A superflat or a debug world has one biome (`FixedBiomeSource`).
    One(String),
}

impl Biomes for Source {
    fn at(&self, places: &[[i32; 3]]) -> Vec<Option<String>> {
        match self {
            Self::Terrain(terrain) => terrain.noise_biomes(places),
            Self::One(biome) => vec![Some(biome.clone()); places.len()],
        }
    }
}

impl Source {
    /// `possibleBiomes`.
    fn possible(&self) -> Vec<String> {
        let terrain = match self {
            Self::Terrain(terrain) => terrain,
            Self::One(biome) => return vec![biome.clone()],
        };
        let biomes = RefCell::new(BTreeSet::new());
        // It is asked of every biome there can be, before any place is looked at. With none allowed it ends there.
        let allowed = |biome: &str| {
            biomes.borrow_mut().insert(biome.to_owned());
            false
        };
        let search = BiomeSearch { allowed: &allowed, origin: [0; 3], radius: 1, horizontal: 64, vertical: 64, min_y: 0, max_y: 1 };
        terrain.find_closest_biome(&search);
        biomes.into_inner().into_iter().collect()
    }
}

fn text(tag: Option<&Tag>) -> Option<String> {
    match tag? {
        Tag::String(text) => Some(text.to_string_lossy().into()),
        _ => None,
    }
}

/// The one biome of a superflat or debug Overworld. The game makes no other dimension that way.
fn one(game: &Game<'_>, dim: Dim) -> Option<String> {
    if dim != Dim::Overworld {
        return None;
    }
    let generator = game.level.world_gen_settings.as_ref()?.get("dimensions")?.get("minecraft:overworld")?.get("generator")?;
    let biome = match text(generator.get("type"))?.trim_start_matches("minecraft:") {
        "debug" => None,
        "flat" => text(generator.get("settings").and_then(|settings| settings.get("biome"))),
        _ => return None,
    };
    let biome = biome.unwrap_or_else(|| "minecraft:plains".into());
    Some(if biome.contains(':') { biome } else { format!("minecraft:{biome}") })
}

fn source(game: &Game<'_>, dim: Dim) -> Option<Source> {
    if let Some(biome) = one(game, dim) {
        return Some(Source::One(biome));
    }
    let id = dim.id();
    let terrain = if dim == game.dim {
        game.end.locator()
    } else if game.levels.parked_of(id).is_some() {
        game.levels.parked_locator_of(id)
    } else {
        // Not open. This reads what makes it, and closes it again.
        match game.open_level(dim) {
            Ok(level) => level.locator,
            Err(error) => {
                { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[naturescompass] couldn't open {id}: {error}"); }
                None
            }
        }
    };
    terrain.map(Source::Terrain)
}

pub(in crate::game) fn answer(game: &Game<'_>, level: LevelRef, question: Question) -> Option<Answer> {
    Some(match question {
        Question::Ground => {
            let shape = game.native_level_world(level)?.shape;
            let biomes = Arc::new(source(game, Dim::from_id(level.dimension_id()))?);
            Answer::Ground(Ground { biomes, heights: [shape.min_y, shape.max_y() - 1] })
        }
        Question::Dimensions => Answer::Dimensions(kept_dimensions(Dim::all().iter().map(|dim| dim.id().to_owned()).collect(), |id| {
            source(game, Dim::from_id(id)).map(|source| source.possible()).unwrap_or_default()
        })),
        Question::Rights(player) => {
            let cheats = !game.is_dedicated_server() && game.allow_commands();
            // `PlayerList.getOps`, where an entry can have level 0 too.
            let listed = game.lan.as_ref().is_some_and(|lan| {
                lan.hub.singleplayer_owner != Some(player) && lan.hub.ops.contains_key(&player)
            });
            Answer::Rights(Rights { cheats, operator: listed || game.operator_level(player).is_some_and(|level| level > 0) })
        }
    })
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
    for (slot, stack) in changed.into_iter().filter(|(_, stack)| open && &*stack.item == "naturescompass:naturescompass") {
        let item = game.to_network(&Some(stack));
        game.send_play(Serverbound::SetCreativeModeSlot(SetCreativeModeSlot { slot, item }));
    }
}
