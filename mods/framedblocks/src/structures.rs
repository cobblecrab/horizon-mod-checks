//! What is inside a frame turns along when a structure is placed turned or mirrored: `applyStructureRotation` of the original. That goes for
//! `/place template`, structure blocks, jigsaws and structures of new land, on the threads that make those too.
use std::cell::Cell;
use std::sync::OnceLock;

use mod_api::{Compound, StructureMirror, StructureRotation, StructureTransform, Tag, TransformRefusal, WorldgenHost};

use crate::frame::{self, CAMOS};
use crate::tables::{State, tables};
use crate::{bent, fluid, place};

/// Mirrors a saved state of any block and then turns it, as the game does with the blocks of a structure.
pub type Turn = fn(&Tag, StructureTransform) -> Option<Tag>;

/// The game's own part of it, `crate::game::world_entry::fnr_framedblocks_turns`.
static TURN: OnceLock<Turn> = OnceLock::new();

pub fn ready(turn: Turn) {
    let _ = TURN.set(turn);
}

thread_local! {
    /// The frame that is being placed, as it stands there after the turn. The game asks for the state right before what is inside it, on
    /// the same thread.
    static PLACING: Cell<Option<(u16, State)>> = const { Cell::new(None) };
}

pub fn placing(context: &dyn WorldgenHost, state: mod_api::BlockState) {
    PLACING.set(place::own(context, state).filter(|(number, _)| bent::is_bent(&tables().blocks[usize::from(*number)])));
}

/// What is saved of a frame, turned along.
pub fn turned(data: &Compound, by: StructureTransform) -> Result<Compound, TransformRefusal> {
    let frame = PLACING.take();
    let mut data = data.clone();
    if by == StructureTransform::new(StructureRotation::None, StructureMirror::None) {
        return Ok(data);
    }
    let quarters = by.rotation as usize;
    let mirror = match by.mirror {
        StructureMirror::LeftRight => Some(2),
        StructureMirror::FrontBack => Some(0),
        _ => None,
    };
    for name in CAMOS {
        let Some(camo) = data.get_mut(&name.into()) else { continue };
        if fluid::is_saved(camo) {
            let Tag::Compound(parts) = camo else { continue };
            fluid::turn_saved(parts, mirror, quarters);
        } else if let Some(state) = camo.get("state")
            && let Some(state) = TURN.get().and_then(|turn| turn(state, by))
            && let Tag::Compound(parts) = camo
        {
            parts.insert("state".into(), state);
        }
    }
    if let Some((number, own)) = frame
        && let Some(Tag::Int(offsets)) = data.get_mut(&frame::PUSHED.into())
    {
        *offsets = bent::turned(&tables().blocks[usize::from(number)], own, *offsets, mirror, quarters);
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flows(dir: &str) -> Tag {
        let text = |text: &str| Tag::String(text.into());
        Tag::Compound([("type".into(), text(fluid::FLUID)), ("fluid".into(), text("minecraft:water")), ("flow_dir".into(), text(dir))].into())
    }

    fn after(dir: &str, rotation: StructureRotation, mirror: StructureMirror) -> Tag {
        let data = [("camo_two".into(), flows(dir))].into();
        turned(&data, StructureTransform::new(rotation, mirror)).unwrap().remove(&"camo_two".into()).unwrap()
    }

    #[test]
    fn a_fluid_is_mirrored_first_and_then_turned() {
        use StructureMirror::{FrontBack, LeftRight, None as Same};
        assert_eq!(after("north", StructureRotation::Clockwise90, Same), flows("east"));
        assert_eq!(after("north", StructureRotation::Clockwise90, LeftRight), flows("west"));
        assert_eq!(after("north", StructureRotation::None, FrontBack), flows("north"));
        assert_eq!(after("east", StructureRotation::Counterclockwise90, FrontBack), flows("south"));
        assert_eq!(after("up", StructureRotation::Clockwise180, LeftRight), flows("up"));
    }

    #[test]
    fn a_block_can_be_saved_as_only_its_name() {
        let state = |state: Tag| Tag::Compound([("type".into(), Tag::String(crate::camo::BLOCK.into())), ("state".into(), state)].into());
        let long = Tag::Compound([("id".into(), Tag::String("minecraft:stone".into()))].into());
        for saved in [Tag::String("stone".into()), long] {
            assert_eq!(crate::camo::name(&state(saved)).as_deref(), Some("minecraft:stone"));
        }
    }
}
