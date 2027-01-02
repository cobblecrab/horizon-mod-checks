//! The original has its own copy of the game's 20 shipwrecks. They were placed in an empty world and saved again, so their
//! stairs, fences and doors look at each other already, and there's air around them. This does the same with the game's.
use std::collections::BTreeMap;

use crate::land::{At, Side, beside};

/// A block and its properties.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub name: String,
    pub properties: BTreeMap<String, String>,
}

pub type Ship = BTreeMap<At, Cell>;

impl Cell {
    fn is(&self, kind: &str) -> bool {
        self.name.strip_suffix(kind).is_some_and(|rest| rest.ends_with('_'))
    }
    fn get(&self, name: &str) -> &str {
        self.properties.get(name).map_or("", String::as_str)
    }
    fn set(&mut self, name: &str, value: &str) {
        self.properties.insert(name.into(), value.into());
    }
    fn facing(&self) -> Side {
        Side::AROUND.into_iter().find(|side| side.name() == self.get("facing")).unwrap_or(Side::North)
    }
}

fn left(side: Side) -> Side {
    side.clockwise().opposite()
}

/// `StairBlock.getStairsShape`.
fn shape(ship: &Ship, at: At, stairs: &Cell) -> &'static str {
    let (facing, half) = (stairs.facing(), stairs.get("half"));
    // The stairs on that side, when they go another way at the same height.
    let turned = |side: Side| {
        let other = ship.get(&beside(at, side)).filter(|other| other.is("stairs") && other.get("half") == half)?;
        let other = other.facing();
        (other != facing && other != facing.opposite()).then_some(other)
    };
    let free = |side: Side| {
        let other = ship.get(&beside(at, side));
        !other.is_some_and(|other| other.is("stairs") && other.facing() == facing && other.get("half") == half)
    };
    if let Some(behind) = turned(facing).filter(|behind| free(behind.opposite())) {
        return if behind == left(facing) { "outer_left" } else { "outer_right" };
    }
    if let Some(front) = turned(facing.opposite()).filter(|front| free(*front)) {
        return if front == left(facing) { "inner_left" } else { "inner_right" };
    }
    "straight"
}

/// Whether a block of a ship fills this whole side of its place.
fn sturdy(cell: &Cell, side: Side) -> bool {
    let facing = cell.facing();
    if cell.is("stairs") {
        return match cell.get("shape") {
            "straight" => side == facing,
            "inner_left" => side == facing || side == left(facing),
            "inner_right" => side == facing || side == facing.clockwise(),
            _ => false,
        };
    }
    if cell.is("trapdoor") {
        return cell.get("open") == "true" && side == facing.opposite();
    }
    if cell.is("door") {
        let closed = match (cell.get("open"), cell.get("hinge")) {
            ("true", "right") => left(facing),
            ("true", _) => facing.clockwise(),
            _ => facing,
        };
        return side == closed.opposite();
    }
    cell.is("planks") || cell.is("log") || cell.is("slab") && cell.get("type") == "double"
}

/// Lets all blocks of a ship look at each other.
pub fn join(ship: &mut Ship) {
    let places: Vec<At> = ship.keys().copied().collect();
    for &at in &places {
        let cell = &ship[&at];
        if cell.is("stairs") {
            let shape = shape(ship, at, cell);
            ship.entry(at).and_modify(|cell| cell.set("shape", shape));
        } else if cell.is("door") && cell.get("half") == "lower" {
            // The lower half of a door does as the upper half.
            if let Some(upper) = ship.get(&beside(at, Side::Up)).filter(|upper| upper.name == cell.name).cloned() {
                ship.insert(at, upper);
                ship.entry(at).and_modify(|cell| cell.set("half", "lower"));
            }
        }
    }
    for at in places {
        if !ship[&at].is("fence") {
            continue;
        }
        for side in Side::AROUND {
            let other = ship.get(&beside(at, side));
            let joins = other.is_some_and(|other| other.is("fence") || sturdy(other, side.opposite()));
            ship.entry(at).and_modify(|cell| cell.set(side.name(), if joins { "true" } else { "false" }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(text: &str) -> Cell {
        let (name, properties) = text.split_once('[').unwrap_or((text, "]"));
        let pairs = properties.trim_end_matches(']').split(',').filter_map(|pair| pair.split_once('='));
        Cell { name: format!("minecraft:{name}"), properties: pairs.map(|(name, value)| (name.into(), value.into())).collect() }
    }

    #[test]
    fn blocks_look_at_each_other() {
        let mut ship: Ship = [
            // Its back is to the fence, as the game's own file has it at the back of a ship.
            ([2, 6, 25], "oak_fence[east=false,north=false,south=false,west=false]"),
            ([1, 6, 25], "oak_planks"),
            ([2, 6, 26], "oak_stairs[facing=north,half=top,shape=outer_right]"),
            // Around a corner.
            ([5, 0, 5], "oak_stairs[facing=east,half=bottom,shape=straight]"),
            ([6, 0, 5], "oak_stairs[facing=south,half=bottom,shape=straight]"),
            ([4, 0, 5], "oak_fence[east=true,north=false,south=false,west=false]"),
            ([3, 2, 4], "oak_door[facing=south,half=lower,hinge=right,open=false]"),
            ([3, 3, 4], "oak_door[facing=east,half=upper,hinge=left,open=false]"),
        ]
        .map(|(at, text)| (at, cell(text)))
        .into();
        join(&mut ship);
        assert_eq!(ship[&[2, 6, 26]].get("shape"), "straight");
        assert_eq!(ship[&[2, 6, 25]], cell("oak_fence[east=false,north=false,south=true,west=true]"));
        assert_eq!(ship[&[5, 0, 5]].get("shape"), "outer_right");
        assert_eq!(ship[&[6, 0, 5]].get("shape"), "straight");
        assert_eq!(ship[&[4, 0, 5]].get("east"), "false");
        assert_eq!(ship[&[3, 2, 4]], cell("oak_door[facing=east,half=lower,hinge=left,open=false]"));
    }
}
