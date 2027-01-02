use super::*;
use std::collections::BTreeMap;

/// A world of garage doors of one kind (`Some(open)`) and stone (`None`).
#[derive(Clone, Default, PartialEq, Debug)]
struct Small(BTreeMap<Pos, Option<bool>>);

impl World for Small {
    type State = ();
    fn piece(&self, pos: Pos) -> Option<Piece<()>> {
        self.0.get(&pos).copied().flatten().map(|open| Piece { state: (), open })
    }
    fn is_air(&self, pos: Pos) -> bool {
        !self.0.contains_key(&pos)
    }
    fn lowest(&self) -> i32 {
        0
    }
    fn set_open(&mut self, pos: Pos, (): (), open: bool) {
        self.0.insert(pos, Some(open));
    }
    fn put_middle(&mut self, pos: Pos, (): ()) {
        self.0.insert(pos, Some(false));
    }
    fn take(&mut self, pos: Pos) {
        self.0.remove(&pos);
    }
}

fn three_wide(ground: bool) -> Small {
    let mut world = Small::default();
    for x in 0..3 {
        world.0.insert([x, 5, 0], Some(true));
        if ground {
            world.0.insert([x, 1, 0], None);
        }
    }
    world
}

#[test]
fn the_whole_door_closes_to_the_ground_and_opens_from_any_piece() {
    let open = three_wide(true);
    let mut world = open.clone();
    toggle(&mut world, [1, 5, 0], false, ());
    assert_eq!(world.0.values().filter(|piece| **piece == Some(false)).count(), 3 * 4);
    toggle(&mut world, [2, 3, 0], true, ());
    assert_eq!(world, open);
}

#[test]
fn it_stops_at_the_bottom_of_the_world() {
    let mut world = three_wide(false);
    toggle(&mut world, [0, 5, 0], false, ());
    assert_eq!(world.0.len(), 3 * 6);
    assert_eq!(world.0.keys().map(|pos| pos[1]).min(), Some(0));
}

#[test]
fn a_column_closes_only_as_far_as_there_is_air() {
    let mut world = three_wide(true);
    world.0.insert([1, 3, 0], None);
    toggle(&mut world, [0, 5, 0], false, ());
    assert!(world.piece([1, 4, 0]).is_some() && world.is_air([1, 2, 0]) && world.piece([0, 2, 0]).is_some());
}
