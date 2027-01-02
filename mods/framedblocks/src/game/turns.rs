// The game's own way to turn and mirror a saved block state, for what is inside the frames of a structure:
// `crate::game::world_entry::fnr_framedblocks_turns`. It is asked on the threads that make new land too, where no game is at hand.
use ::horizon_core::nbt::Tag;
use ::horizon_world::registry::BlockRegistry;
use ::horizon_world::worldgen::structure::{Mirror, Rotation, StateTransforms};
use ::mod_api::{StructureMirror, StructureRotation, StructureTransform};
use ::std::{path::PathBuf, sync::OnceLock};

use super::*;

static FROM: OnceLock<(&'static BlockRegistry, PathBuf)> = OnceLock::new();
/// Read the first time that a structure with frames is turned.
static TABLES: OnceLock<Option<StateTransforms>> = OnceLock::new();

pub(in crate::game) fn ready(game: &Game<'_>) {
    FROM.get_or_init(|| (game.pack.assets.registry, game.options.resources.join("worldgen/blocks/structure-blocks.json")));
    ::mod_framedblocks::structures::ready(turn);
}

fn turn(saved: &Tag, by: StructureTransform) -> Option<Tag> {
    let (registry, file) = FROM.get()?;
    let tables = TABLES.get_or_init(|| StateTransforms::from_json(&::std::fs::read_to_string(file).ok()?, registry.len()).ok()).as_ref()?;
    let state = ::horizon_client::entity_nbt::state_from_nbt(registry, saved)?;
    let mirror = match by.mirror {
        StructureMirror::LeftRight => Mirror::LeftRight,
        StructureMirror::FrontBack => Mirror::FrontBack,
        _ => Mirror::None,
    };
    let rotation = match by.rotation {
        StructureRotation::Clockwise90 => Rotation::Clockwise90,
        StructureRotation::Clockwise180 => Rotation::Clockwise180,
        StructureRotation::Counterclockwise90 => Rotation::Counterclockwise90,
        _ => Rotation::None,
    };
    let to = tables.rotate_at(tables.mirror_at(state, [0; 3], mirror), [0; 3], rotation);
    (to != state).then(|| ::horizon_client::entity_nbt::state_to_nbt(registry, to))
}
