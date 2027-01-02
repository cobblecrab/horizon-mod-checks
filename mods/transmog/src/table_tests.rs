use super::*;

/// An item, what it looks like, and how many. Everything stacks to 64 but swords.
#[derive(Clone, Debug, PartialEq)]
struct Pile(&'static str, Option<&'static str>, u32);

struct Window {
    slots: Vec<Option<Pile>>,
    held: Option<Pile>,
    thrown: Vec<Pile>,
    fuel: i32,
    server: bool,
    /// What the game's own click does here.
    plain: fn(&mut Window),
}

impl Window {
    fn new(fuel: i32) -> Self {
        Window { slots: vec![None; END], held: None, thrown: Vec::new(), fuel, server: true, plain: |_| {} }
    }
    fn with(mut self, slot: usize, pile: Pile) -> Self {
        self.slots[slot] = Some(pile);
        self
    }
    fn settled(mut self) -> Self {
        settle(&mut self);
        self
    }
    fn full(mut self) -> Self {
        for slot in &mut self.slots[BAG..END] {
            slot.get_or_insert(Pile("dirt", None, 64));
        }
        self
    }
    fn count(&self, item: &str) -> u32 {
        self.slots[BAG..].iter().flatten().filter(|pile| pile.0 == item).map(|pile| pile.2).sum()
    }
}

impl Slots for Window {
    type Stack = Pile;
    fn get(&self, slot: usize) -> Option<Pile> {
        self.slots[slot].clone()
    }
    fn set(&mut self, slot: usize, stack: Option<Pile>) {
        self.slots[slot] = stack;
    }
    fn holds(&self, slot: usize, stack: &Pile) -> u32 {
        match slot {
            LOOK => 1,
            FUEL if stack.0 != "shard" => 0,
            OUTPUT => 0,
            _ => self.most(stack),
        }
    }
    fn gives(&self, _: usize) -> bool {
        true
    }
    fn carried(&self) -> Option<Pile> {
        self.held.clone()
    }
    fn set_carried(&mut self, stack: Option<Pile>) {
        self.held = stack;
    }
    fn throw(&mut self, stack: Pile) {
        self.thrown.push(stack);
    }
    fn plain(&mut self) {
        (self.plain)(self);
    }
    fn fuel(&self) -> i32 {
        self.fuel
    }
    fn set_fuel(&mut self, fuel: i32) {
        self.fuel = fuel;
    }
    fn makes_results(&self) -> bool {
        self.server
    }
    fn count(stack: &Pile) -> u32 {
        stack.2
    }
    fn with_count(stack: &Pile, count: u32) -> Pile {
        Pile(stack.0, stack.1, count)
    }
    fn most(&self, stack: &Pile) -> u32 {
        if stack.0 == "sword" { 1 } else { 64 }
    }
    fn same_item(one: &Pile, other: &Pile) -> bool {
        one.0 == other.0
    }
    fn stacks_with(one: &Pile, other: &Pile) -> bool {
        (one.0, one.1) == (other.0, other.1)
    }
    fn is_fuel(&self, stack: &Pile) -> bool {
        stack.0 == "shard"
    }
    fn changed(&self, item: &Pile, look: Option<&Pile>) -> Option<Pile> {
        let look = look.map(|look| look.1.unwrap_or(look.0));
        (look != item.1).then_some(Pile(item.0, look, 1))
    }
}

#[test]
fn a_shard_burns_when_the_last_one_is_used_up() {
    let window = Window::new(0).with(FUEL, Pile("shard", None, 2)).settled();
    assert_eq!((window.fuel, window.slots[FUEL].clone()), (3, Some(Pile("shard", None, 1))));
    let window = Window::new(1).with(FUEL, Pile("shard", None, 1)).settled();
    assert_eq!((window.fuel, window.slots[FUEL].clone()), (1, Some(Pile("shard", None, 1))));
}

#[test]
fn the_output_follows_what_is_in_the_table() {
    let made = |fuel, item: Pile, look: Option<Pile>| {
        let mut window = Window::new(fuel).with(ITEM, item);
        window.slots[LOOK] = look;
        window.settled().slots[OUTPUT].clone()
    };
    let boots = Some(Pile("boots", None, 1));
    assert_eq!(made(1, Pile("hat", None, 5), boots.clone()), Some(Pile("hat", Some("boots"), 1)));
    assert_eq!(made(0, Pile("hat", None, 5), boots.clone()), None, "no fuel");
    assert_eq!(made(1, Pile("hat", Some("boots"), 1), boots), None, "it looks like that already");
    assert_eq!(made(1, Pile("hat", Some("boots"), 1), None), Some(Pile("hat", None, 1)), "takes the look off");
    assert_eq!(made(1, Pile("hat", None, 1), None), None);
    let looks_like_a_hat = Some(Pile("boots", Some("hat"), 1));
    assert_eq!(made(1, Pile("cap", None, 1), looks_like_a_hat), Some(Pile("cap", Some("hat"), 1)), "a look is passed on");
}

#[test]
fn taking_the_output_costs_one_item_and_one_fuel() {
    let mut window = Window::new(1).with(ITEM, Pile("hat", None, 2)).with(LOOK, Pile("boots", None, 1)).settled();
    window.plain = |window| window.held = window.slots[OUTPUT].take();
    click(&mut window, Some(OUTPUT), Click::Pickup);
    assert_eq!(window.held, Some(Pile("hat", Some("boots"), 1)));
    assert_eq!((window.fuel, window.slots[ITEM].clone()), (0, Some(Pile("hat", None, 1))));
    assert_eq!(window.slots[OUTPUT], None, "the fuel is used up");
}

#[test]
fn shift_clicking_the_output_goes_on_until_something_runs_out() {
    let start = || Window::new(3).with(ITEM, Pile("hat", None, 5)).with(LOOK, Pile("boots", None, 1));
    let mut window = start().settled();
    click(&mut window, Some(OUTPUT), Click::QuickMove);
    assert_eq!((window.count("hat"), window.fuel), (3, 0));
    assert_eq!(window.slots[END - 1], Some(Pile("hat", Some("boots"), 3)), "from the last slot backwards");

    let mut window = start().with(FUEL, Pile("shard", None, 1)).settled();
    click(&mut window, Some(OUTPUT), Click::QuickMove);
    assert_eq!((window.count("hat"), window.fuel, window.slots[ITEM].clone()), (5, 1, None));

    let mut window = start().full().settled();
    click(&mut window, Some(OUTPUT), Click::QuickMove);
    assert_eq!((window.fuel, window.slots[ITEM].clone()), (3, Some(Pile("hat", None, 5))), "no room, no cost");
}

#[test]
fn an_output_somebody_else_used_the_fuel_of_is_free() {
    let mut window = Window::new(1).with(ITEM, Pile("hat", None, 2)).with(LOOK, Pile("boots", None, 1)).settled();
    window.fuel = 0;
    click(&mut window, Some(OUTPUT), Click::Throw { all: false });
    assert_eq!(window.thrown, [Pile("hat", Some("boots"), 1)]);
    assert_eq!((window.fuel, window.slots[ITEM].clone()), (0, Some(Pile("hat", None, 1))));
}

#[test]
fn throwing_with_ctrl_makes_and_throws_all_of_them() {
    let mut window = Window::new(3).with(ITEM, Pile("hat", None, 2)).with(LOOK, Pile("boots", None, 1)).settled();
    click(&mut window, Some(OUTPUT), Click::Throw { all: true });
    assert_eq!(window.thrown.len(), 2);
    assert_eq!((window.fuel, window.slots[ITEM].clone()), (1, None));
    let mut window = Window::new(0).with(BAG, Pile("dirt", None, 9));
    click(&mut window, Some(BAG), Click::Throw { all: true });
    assert_eq!(window.thrown, [Pile("dirt", None, 9)]);
}

#[test]
fn shift_clicking_shards_fills_the_fuel_first() {
    let mut window = Window::new(0).with(BAG, Pile("shard", None, 5));
    click(&mut window, Some(BAG), Click::QuickMove);
    assert_eq!((window.fuel, window.slots[FUEL].clone(), window.slots[BAG].clone()), (3, Some(Pile("shard", None, 4)), None));

    // What doesn't fit goes on into the other slots, as in the original.
    let mut window = Window::new(1).with(FUEL, Pile("shard", None, 60)).with(BAG, Pile("shard", None, 10));
    click(&mut window, Some(BAG), Click::QuickMove);
    assert_eq!(window.slots[FUEL], Some(Pile("shard", None, 64)));
    assert_eq!(window.slots[ITEM], Some(Pile("shard", None, 6)));

    // A full fuel slot leaves them where they are.
    let mut window = Window::new(1).with(FUEL, Pile("shard", None, 64)).with(BAG, Pile("shard", None, 10));
    click(&mut window, Some(BAG), Click::QuickMove);
    assert_eq!((window.slots[ITEM].clone(), window.slots[BAG].clone()), (None, Some(Pile("shard", None, 10))));
}

#[test]
fn shift_clicking_fills_the_item_then_the_look_then_changes_rows() {
    let mut window = Window::new(1).with(BAG, Pile("sword", None, 1)).with(BAG + 1, Pile("hat", None, 3));
    click(&mut window, Some(BAG), Click::QuickMove);
    click(&mut window, Some(BAG + 1), Click::QuickMove);
    assert_eq!(window.slots[ITEM], Some(Pile("sword", None, 1)));
    assert_eq!(window.slots[LOOK], Some(Pile("hat", None, 1)));
    assert_eq!(window.slots[OUTPUT], Some(Pile("sword", Some("hat"), 1)));
    // The two that are left go to the hotbar in the same click, as the game goes on while the slot holds the same item.
    assert_eq!((window.slots[BAG + 1].clone(), window.slots[HOTBAR].clone()), (None, Some(Pile("hat", None, 2))));
    click(&mut window, Some(HOTBAR), Click::QuickMove);
    assert_eq!(window.slots[BAG], Some(Pile("hat", None, 2)));
}

#[test]
fn shift_clicking_the_table_gives_things_back() {
    let mut window = Window::new(1).with(ITEM, Pile("hat", None, 5)).with(BAG + 3, Pile("hat", None, 63)).settled();
    click(&mut window, Some(ITEM), Click::QuickMove);
    assert_eq!(window.slots[ITEM], None);
    assert_eq!((window.slots[BAG].clone(), window.slots[BAG + 3].clone()), (Some(Pile("hat", None, 4)), Some(Pile("hat", None, 64))));
}

#[test]
fn a_double_click_gathers_the_output_too() {
    let mut window = Window::new(3)
        .with(ITEM, Pile("hat", None, 5))
        .with(LOOK, Pile("boots", None, 1))
        .with(BAG, Pile("hat", Some("boots"), 64))
        .with(BAG + 1, Pile("hat", Some("boots"), 7))
        .settled();
    window.held = Some(Pile("hat", Some("boots"), 1));
    click(&mut window, Some(END - 1), Click::PickupAll { backwards: false });
    // One output in each of the two rounds, the seven, and the rest from the full pile.
    assert_eq!(window.held, Some(Pile("hat", Some("boots"), 64)));
    assert_eq!((window.fuel, window.slots[ITEM].clone()), (1, Some(Pile("hat", None, 3))));
    assert_eq!(window.slots[BAG], Some(Pile("hat", Some("boots"), 10)));
}

#[test]
fn a_players_own_copy_leaves_the_output_to_the_server() {
    let mut window = Window::new(1).with(ITEM, Pile("hat", None, 2)).with(LOOK, Pile("boots", None, 1));
    window.server = false;
    window.slots[OUTPUT] = Some(Pile("hat", Some("boots"), 1));
    click(&mut window, Some(OUTPUT), Click::QuickMove);
    assert_eq!((window.count("hat"), window.fuel, window.slots[OUTPUT].clone()), (1, 0, None));
    window.fuel = 2;
    window.slots[OUTPUT] = Some(Pile("hat", Some("boots"), 1));
    window.plain = |window| window.held = window.slots[ITEM].take();
    click(&mut window, Some(ITEM), Click::Pickup);
    assert_eq!(window.slots[OUTPUT], None, "without an item there is no output, which it does know");
}

#[test]
fn an_empty_click_on_the_table_burns_a_waiting_shard() {
    let mut window = Window::new(0).with(FUEL, Pile("shard", None, 1));
    click(&mut window, Some(BAG), Click::Pickup);
    assert_eq!(window.fuel, 0, "a click elsewhere doesn't");
    click(&mut window, Some(LOOK), Click::DragOverOne(LOOK));
    assert_eq!((window.fuel, window.slots[FUEL].clone()), (3, None));
}
