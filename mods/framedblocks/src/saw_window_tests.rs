//! Clicks in the framing saw's window, with a made-up game. What Java does with the same clicks was tried in both windows.
use super::*;
use mod_api::prelude::*;
use mod_api::testing::FakeHost;
use mod_api::Identifier;

const CUBE: usize = 0;
const SLAB: usize = 1;
const RAIL: usize = 2;

struct Test {
    host: FakeHost,
    items: Vec<ItemKey>,
    window: Window,
    hands: Hands,
}

impl Test {
    /// The saw knows slabs (half a cube).
    fn new(chosen: usize) -> Self {
        let mut host = FakeHost::new();
        let names = ["framedblocks:framed_cube", "framedblocks:framed_slab", "minecraft:rail"];
        let names = names.map(|name| Identifier::parse(name).unwrap());
        host.registries.resolve_items(names.clone()).unwrap();
        let items: Vec<ItemKey> = names.iter().map(|name| host.item_key(name).unwrap()).collect();
        let make = |at: usize, material: i32| Recipe {
            id: names[at].to_string(),
            material,
            additives: Vec::new(),
            result: ItemStack::of(items[at]),
            most: 64,
        };
        let mut saw = Saw::default();
        for recipe in [make(CUBE, 6144), make(SLAB, 3072)] {
            saw.add(recipe, false);
        }
        let place = (host.level("minecraft:overworld").unwrap(), [0; 3]);
        let window = Window { place, chosen, saw: Arc::new(saw), seen: Default::default(), changed: false };
        Self { host, items, window, hands: Hands { slots: vec![None; ALL], offhand: None, carried: None } }
    }

    fn set(&mut self, slot: usize, item: usize, count: u32) -> &mut Self {
        self.hands.slots[slot] = ItemStack::new(self.items[item], count);
        self.hands.slots[RESULT] = self.window.look(&self.host, &self.hands.slots[..RESULT]);
        self
    }

    fn click(&mut self, slot: usize, button: i32, kind: i32) -> (usize, u32) {
        let (thrown, made) = click(&self.host, &mut self.window, &mut self.hands, (slot, button, kind));
        (thrown.len(), made)
    }

    fn at(&self, slot: usize) -> Option<(usize, u32)> {
        self.known(&self.hands.slots[slot])
    }

    fn known(&self, stack: &Stack) -> Option<(usize, u32)> {
        stack.as_ref().map(|stack| (self.items.iter().position(|item| *item == stack.item()).unwrap(), stack.count()))
    }
}

#[test]
fn a_click_takes_one_turn() {
    let mut test = Test::new(1);
    test.set(INPUT, CUBE, 3);
    assert_eq!(test.at(RESULT), Some((SLAB, 2)));
    assert_eq!(test.click(RESULT, 0, PICKUP), (0, 2));
    assert_eq!((test.known(&test.hands.carried), test.at(INPUT)), (Some((SLAB, 2)), Some((CUBE, 2))));
    // Also with the right button, and on top of what is on the mouse.
    test.click(RESULT, 1, PICKUP);
    assert_eq!(test.known(&test.hands.carried), Some((SLAB, 4)));
    test.hands.carried = ItemStack::new(test.items[SLAB], 63);
    assert_eq!(test.click(RESULT, 0, PICKUP), (0, 0));
    assert_eq!(test.at(INPUT), Some((CUBE, 1)));
}

#[test]
fn shift_makes_as_many_as_there_are() {
    let mut test = Test::new(1);
    test.set(INPUT, CUBE, 35);
    test.click(RESULT, 0, QUICK_MOVE);
    // The last slot of the hotbar comes first.
    assert_eq!((test.at(ALL - 1), test.at(ALL - 2)), (Some((SLAB, 64)), Some((SLAB, 6))));
    assert_eq!((test.at(INPUT), test.at(RESULT)), (None, None));
}

#[test]
fn shift_moves_things_where_they_belong() {
    let mut test = Test::new(1);
    test.set(5, CUBE, 64).set(6, RAIL, 10).set(7, SLAB, 3);
    for slot in 5..8 {
        test.click(slot, 0, QUICK_MOVE);
    }
    // The slabs can be cut too, but that slot is full.
    assert_eq!((test.at(INPUT), test.at(1), test.at(7)), (Some((CUBE, 64)), Some((RAIL, 10)), Some((SLAB, 3))));
    test.click(1, 0, QUICK_MOVE);
    assert_eq!((test.at(1), test.at(ALL - 1)), (None, Some((RAIL, 10))));
}

#[test]
fn a_number_key_only_fills_an_empty_place() {
    let mut test = Test::new(1);
    test.set(INPUT, CUBE, 2).set(SLOTS + MIDDLE, RAIL, 1);
    assert_eq!(test.click(RESULT, 0, SWAP), (0, 0));
    assert_eq!(test.click(RESULT, 1, SWAP), (0, 2));
    assert_eq!(test.click(RESULT, OFFHAND, SWAP), (0, 2));
    assert_eq!((test.at(SLOTS + MIDDLE + 1), test.known(&test.hands.offhand), test.at(INPUT)), (Some((SLAB, 2)), Some((SLAB, 2)), None));
}

#[test]
fn throwing_with_control_throws_everything() {
    let mut test = Test::new(1);
    test.set(INPUT, CUBE, 4);
    assert_eq!(test.click(RESULT, 0, THROW), (1, 2));
    assert_eq!(test.click(RESULT, 1, THROW), (3, 6));
    assert_eq!((test.at(INPUT), test.at(RESULT)), (None, None));
}

#[test]
fn only_these_clicks_are_ours() {
    assert!(is_ours(RESULT as i32, PICKUP) && is_ours(0, QUICK_MOVE) && is_ours(40, QUICK_MOVE));
    assert!(!is_ours(0, PICKUP) && !is_ours(41, QUICK_MOVE) && !is_ours(-999, THROW) && !is_ours(RESULT as i32, 5));
}
