// The same in each of Macaw's mods: change tools/macaw/shared, then run tools/macaw/generate.py.
//! Which way a block looks: `HorizontalDirectionalBlock.FACING` as the originals use it.
use mod_api::{BlockState, Direction, LevelHost, MirrorEvent, PlacementSource, RotateEvent, StateForPlacementEvent, StructureRotation, WorldgenHost};

/// Clockwise, seen from above.
const ROUND: [&str; 4] = ["south", "west", "north", "east"];

fn turned(side: &str, quarters: usize) -> Option<&'static str> {
    let at = ROUND.iter().position(|one| *one == side)?;
    Some(ROUND[(at + quarters) % 4])
}

/// `UseOnContext.getHorizontalDirection`: where who places it looks.
pub fn looks(placer: PlacementSource) -> &'static str {
    match placer {
        PlacementSource::Player { yaw, .. } => {
            let quarter = (f64::from(yaw) / 90.0 + 0.5).floor() as i64;
            ROUND[(quarter & 3) as usize]
        }
        PlacementSource::Directional { direction } => match direction {
            Direction::South => "south",
            Direction::West => "west",
            Direction::East => "east",
            _ => "north",
        },
        _ => "north",
    }
}

/// `getStateForPlacement`: a quarter turn clockwise from where the player looks. Fences has none that are put down this way.
#[allow(dead_code)]
pub fn placed(level: &dyn LevelHost, event: &StateForPlacementEvent<'_>) -> Option<BlockState> {
    level.state_with_property(event.state, "facing", turned(looks(event.context.placer()), 1)?)
}

/// `rotate`: a structure turns it along.
pub fn rotate(context: &dyn WorldgenHost, event: &mut RotateEvent<'_>) {
    let quarters = match event.rotation {
        StructureRotation::Clockwise90 => 1,
        StructureRotation::Clockwise180 => 2,
        StructureRotation::Counterclockwise90 => 3,
        _ => 0,
    };
    let side = context.state_property(event.state, "facing");
    if let Some(side) = side.and_then(|side| turned(&side, quarters))
        && let Some(state) = context.state_with_property(event.state, "facing", side)
    {
        *event.rotated = state;
    }
}

/// `mirror`: the originals leave it as it is. Horizon would make it look north.
pub fn mirror(event: &mut MirrorEvent<'_>) {
    *event.mirrored = event.state;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_looks_where_java_says() {
        for (yaw, side) in [(0.0, "south"), (44.9, "south"), (45.0, "west"), (180.0, "north"), (-180.0, "north"), (-90.0, "east"), (314.0, "east"), (720.0, "south")] {
            assert_eq!(looks(PlacementSource::Player { yaw, pitch: 0.0, sneaking: false }), side, "{yaw}");
        }
        assert_eq!(looks(PlacementSource::Directional { direction: Direction::Up }), "north");
        assert_eq!(turned("north", 1), Some("east"));
        assert_eq!(turned("up", 1), None);
    }
}
