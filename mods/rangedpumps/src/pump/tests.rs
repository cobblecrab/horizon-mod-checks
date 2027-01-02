use std::collections::BTreeSet;

use super::*;

const PUMP: Pos = [10, 70, -3];
const LIMITS: Limits = Limits { tank: 32_000, energy: 32_000 };

fn liquid(id: &str) -> Liquid {
    Liquid { id: id.into(), components: Compound::new() }
}

fn water(amount: i32) -> Option<(Liquid, i32)> {
    Some((liquid("minecraft:water"), amount))
}

/// Land that holds only what a test puts there.
#[derive(Default)]
struct Land {
    powered: bool,
    sources: BTreeMap<Pos, &'static str>,
    later: BTreeSet<Pos>,
    /// How much still goes in each tank beside the pump.
    room: Vec<i32>,
    looked: Vec<Pos>,
    taken: Vec<Pos>,
    offers: Vec<i32>,
}

impl World for Land {
    fn powered(&mut self) -> bool {
        self.powered
    }
    fn lowest(&mut self) -> i32 {
        -64
    }
    fn tanks(&mut self) -> i32 {
        self.room.len() as i32
    }
    fn give(&mut self, tank: i32, _: &Liquid, amount: i32) -> i32 {
        self.offers.push(amount);
        let room = &mut self.room[tank as usize];
        let took = amount.min(*room);
        *room -= took;
        took
    }
    fn look(&mut self, pos: Pos, _: Option<&Liquid>, _: bool) -> Found {
        self.looked.push(pos);
        if self.later.contains(&pos) {
            return Found::Later;
        }
        self.sources.get(&pos).map_or(Found::Nothing, |id| Found::Source(liquid(id)))
    }
    fn take(&mut self, pos: Pos) {
        self.sources.remove(&pos);
        self.taken.push(pos);
    }
}

fn pump(energy: i32) -> Pump {
    Pump { energy, tank: None, scan: Scan::START }
}

/// `PumpBlockEntity.getColumn` of the original, word for word.
fn column_of_the_original(range: i32, mut index: i32) -> Pos {
    let offset = |x: i32, y: i32, z: i32| [PUMP[0] + x, PUMP[1] + y, PUMP[2] + z];
    if range == -1 {
        return offset(0, -1, 0);
    }
    let hl = 3 + 2 * range;
    let vl = 1 + 2 * range;
    if index < hl {
        return offset(-range - 1 + index, -1, -range - 1);
    }
    index -= hl;
    if index < vl {
        return offset(-range - 1 + vl + 1, -1, -range - 1 + index + 1);
    }
    index -= vl;
    if index < hl {
        return offset(-range - 1 + hl - index - 1, -1, -range - 1 + hl - 1);
    }
    index -= hl;
    offset(-range - 1, -1, -range - 1 + vl - index)
}

#[test]
fn it_goes_through_the_columns_in_the_same_order() {
    for range in -1..=64 {
        let mut seen = BTreeSet::new();
        let scan = Scan { at: None, range, column: 0 };
        for column in 0..scan.columns() {
            assert_eq!(scan.top_of(PUMP, column), column_of_the_original(range, column), "{range} {column}");
            seen.insert(scan.top_of(PUMP, column));
        }
        assert_eq!(seen.len() as i32, scan.columns(), "each column once");
    }
}

#[test]
fn it_goes_down_each_column_and_ends_after_the_last() {
    let mut scan = Scan::START;
    let mut blocks = 0;
    while scan.step(PUMP, -64, 1) {
        blocks += 1;
    }
    // 1, 8 and 16 columns, from the block below the pump down to the lowest layer.
    assert_eq!(blocks, (1 + 8 + 16) * (69 + 64 + 1));
    assert_eq!((scan.range, scan.column), (2, 0));
    assert_eq!(scan.at.unwrap()[1], -64, "it stays where it was");
}

/// The original goes down below the world for good there. The owner chose this instead.
#[test]
fn from_the_lowest_layer_it_goes_through_its_columns_and_ends() {
    let mut scan = Scan::START;
    let mut looked = 0;
    while scan.step([0, -64, 0], -64, 1) {
        looked += 1;
        assert_eq!(scan.at.unwrap()[1], -65, "one look below the world for each column");
    }
    assert_eq!((looked, scan.range), (1 + 8 + 16, 2));
}

#[test]
fn it_takes_a_source_and_pays() {
    let mut land = Land { sources: BTreeMap::from([([10, 69, -3], "minecraft:water")]), ..Land::default() };
    let settings = Settings { per_move: 7, ..Settings::DEFAULT };
    let mut pump = pump(500);
    assert!(!pump.tick(PUMP, &settings, LIMITS, true, &mut land));
    assert_eq!(land.taken, [[10, 69, -3]]);
    assert_eq!((pump.tank.clone(), pump.energy), (water(1000), 393));
    pump.tick(PUMP, &settings, LIMITS, true, &mut land);
    assert_eq!((pump.amount(), pump.energy, pump.scan.at), (1000, 386, Some([10, 68, -3])), "no liquid, so only the move");
    pump.tick(PUMP, &settings, LIMITS, false, &mut land);
    assert_eq!(land.looked.len(), 2, "not its time yet");
}

#[test]
fn it_uses_up_the_last_power() {
    let mut land = Land { sources: BTreeMap::from([([10, 69, -3], "minecraft:lava")]), ..Land::default() };
    let mut pump = pump(1);
    pump.tick(PUMP, &Settings::DEFAULT, LIMITS, true, &mut land);
    assert_eq!((pump.amount(), pump.energy), (1000, 0), "1 is enough for a source that costs 100");
    pump.tick(PUMP, &Settings::DEFAULT, LIMITS, true, &mut land);
    assert_eq!(land.looked.len(), 1, "without power it stands still");
}

/// As the original: a source of another liquid stays, and the pump doesn't come back for it.
#[test]
fn it_leaves_a_source_that_does_not_fit() {
    let mut land = Land { sources: BTreeMap::from([([10, 69, -3], "minecraft:lava")]), ..Land::default() };
    let mut pump = Pump { tank: water(1000), ..pump(500) };
    pump.tick(PUMP, &Settings::DEFAULT, LIMITS, true, &mut land);
    assert_eq!((pump.tank, pump.energy, pump.scan.at), (water(1000), 500, Some([10, 69, -3])));
    assert!(land.taken.is_empty());
}

#[test]
fn states_come_in_the_order_of_the_original() {
    let settings = Settings::DEFAULT;
    let done = Scan { at: None, range: 65, column: 0 };
    let state = |pump: &Pump, powered| pump.state(&settings, || powered);
    assert_eq!(state(&Pump { scan: done, ..pump(0) }, true), State::Done);
    assert_eq!(state(&pump(0), true), State::Redstone);
    assert_eq!(state(&Pump { tank: water(32_000), ..pump(0) }, false), State::Energy);
    assert_eq!(state(&Pump { tank: water(31_001), ..pump(1) }, false), State::Full);
    assert_eq!(state(&Pump { tank: water(31_000), ..pump(1) }, false), State::Working);
}

#[test]
fn everybody_beside_it_is_offered_the_same_share() {
    let mut land = Land { room: vec![0, 100, 5000], ..Land::default() };
    let mut pump = Pump { tank: water(1000), ..pump(0) };
    pump.tick(PUMP, &Settings::DEFAULT, LIMITS, true, &mut land);
    assert_eq!(land.offers, [333, 333, 333]);
    assert_eq!(pump.amount(), 1000 - 100 - 333, "a share that isn't taken stays");
    let mut land = Land { room: vec![5000; 3], ..Land::default() };
    pump.tank = water(2);
    pump.tick(PUMP, &Settings::DEFAULT, LIMITS, true, &mut land);
    assert!(land.offers.is_empty(), "less than one each: nobody gets any");
    let mut land = Land { room: vec![5000], ..Land::default() };
    pump.tick(PUMP, &Settings::DEFAULT, LIMITS, true, &mut land);
    assert_eq!(pump.tank, None);
}

#[test]
fn without_energy_use_it_is_always_full_of_power() {
    let settings = Settings { use_energy: false, ..Settings::DEFAULT };
    let mut pump = pump(0);
    pump.tick(PUMP, &settings, LIMITS, false, &mut Land::default());
    assert_eq!(pump.energy, 32_000);
}

#[test]
fn it_waits_for_another_thread() {
    let mut land = Land { later: BTreeSet::from([[10, 69, -3]]), ..Land::default() };
    let mut pump = pump(500);
    assert!(pump.tick(PUMP, &Settings::DEFAULT, LIMITS, true, &mut land));
    assert_eq!((pump.energy, pump.amount()), (500, 0), "it pays when the liquid is here");
}

#[test]
fn places_are_packed_like_java() {
    // `BlockPos.asLong` of these, written out by hand from its 26, 26 and 12 bits.
    assert_eq!(pack([1, 2, 3]), 1 << 38 | 3 << 12 | 2);
    assert_eq!(pack([-1, -1, -1]), -1);
    for at in [[0, 0, 0], [-1, -64, 1], [29_999_999, 319, -29_999_999], [-29_999_999, -2032, 29_999_999]] {
        assert_eq!(unpack(pack(at)), at);
    }
}

#[test]
fn what_is_written_is_read_again() {
    let mut memory = vec![];
    let mut saved = Compound::new();
    visit(&saved, &mut memory, &Settings::DEFAULT, 0);
    let there = Scan { at: Some([-5, -12, 9]), range: 3, column: 17 };
    let pump = Pump { energy: 77, tank: water(3000), scan: there };
    pump.write(&mut saved, &mut memory);
    assert!(is_tidy(&saved));
    assert_eq!(Pump::read(&saved, &memory), pump);
    assert_eq!(Pump::read(&saved, &[]), pump, "after the land was loaded again");
    assert_eq!(saved.get(&"currentPos".into()), Some(&Tag::Long(pack([-5, -12, 9]))));
}

#[test]
fn a_command_changes_only_what_it_names() {
    let mut memory = vec![];
    let mut saved = Compound::new();
    visit(&saved, &mut memory, &Settings::DEFAULT, 0);
    let pump = Pump { energy: 77, tank: water(3000), scan: Scan { at: Some([1, 2, 3]), range: 3, column: 17 } };
    pump.write(&mut saved, &mut memory);
    for key in ["currentPos", "stacks", "range", "columnIndex", "energy"] {
        saved.remove(&key.into());
    }
    let read = Pump::read(&saved, &memory);
    assert_eq!((read.scan, read.tank), (Scan { at: Some([1, 2, 3]), ..Scan::START }, water(3000)));
    assert_eq!(read.energy, 0);
    saved.insert("energy".into(), Tag::Double(12.9f64.to_bits()));
    saved.insert("nonsense".into(), Tag::Int(1));
    saved.insert("other:mod".into(), Tag::Int(1));
    let mut read = Pump::read(&saved, &memory);
    assert_eq!(read.energy, 12);
    read.energy = 13;
    read.write(&mut saved, &mut memory);
    assert!(!saved.contains_key(&"nonsense".into()) && saved.contains_key(&"other:mod".into()));
}

fn placed() -> (Compound, Vec<i32>) {
    let (mut saved, mut memory) = (Compound::new(), vec![]);
    pump(0).write(&mut saved, &mut memory);
    (saved, memory)
}

#[test]
fn a_pump_with_nothing_to_do_sleeps() {
    let settings = Settings::DEFAULT;
    let (mut saved, mut memory) = placed();
    assert_eq!(visit(&saved, &mut memory, &settings, 100), Next::Sleep, "no power");
    saved.insert("energy".into(), Tag::Int(5000));
    // Its ticks count on while it slept: it moves in the ticks 0, 8, 16 and so on.
    assert_eq!(visit(&saved, &mut memory, &settings, 108), Next::Look);
    for now in 109..116 {
        assert_eq!(visit(&saved, &mut memory, &settings, now), Next::Skip);
    }
    assert_eq!(visit(&saved, &mut memory, &settings, 116), Next::Look);
    saved.insert("range".into(), Tag::Int(65));
    assert_eq!(visit(&saved, &mut memory, &settings, 117), Next::Sleep, "done");
    saved.insert("stacks".into(), stacks(water(1).as_ref()));
    assert_eq!(visit(&saved, &mut memory, &settings, 125), Next::Tick, "somebody else put it in, so it has to be written down");
    // From then on it only offers its liquid between two looks.
    Pump::read(&saved, &memory).write(&mut saved, &mut memory);
    for now in 126..132 {
        assert_eq!(visit(&saved, &mut memory, &settings, now), Next::Give, "it fills its neighbours in every tick");
    }
    assert!(holds_water(&saved));
    assert_eq!(visit(&saved, &mut memory, &settings, 132), Next::Tick);
    // Loaded again: another thread may have taken a source for it.
    assert_eq!(visit(&saved, &mut vec![], &settings, 133), Next::Tick);
}

/// What it finds with an empty tank is offered in the tick after that, as in the original, and not when it looks again.
#[test]
fn a_first_bucket_is_handed_on_at_once() {
    let settings = Settings::DEFAULT;
    let (mut saved, mut memory) = placed();
    saved.insert("energy".into(), Tag::Int(5000));
    assert_eq!(visit(&saved, &mut memory, &settings, 0), Next::Look);
    let mut land = Land { sources: [([10, 69, -3], "minecraft:water")].into(), room: vec![5000], ..Land::default() };
    let mut pump = Pump::read(&saved, &memory);
    pump.tick(PUMP, &settings, LIMITS, true, &mut land);
    pump.write(&mut saved, &mut memory);
    assert_eq!((pump.amount(), land.offers.len()), (BUCKET, 0));
    assert_eq!(visit(&saved, &mut memory, &settings, 1), Next::Give);
}

/// An empty pump that another thread takes a source for asks for the answer in each tick.
#[test]
fn an_answer_is_fetched_at_once() {
    let settings = Settings::DEFAULT;
    let (mut saved, mut memory) = placed();
    saved.insert("energy".into(), Tag::Int(5000));
    assert_eq!(visit(&saved, &mut memory, &settings, 0), Next::Look);
    Memory(&mut memory).set_waits(true);
    assert_eq!(visit(&saved, &mut memory, &settings, 1), Next::Tick);
    assert_eq!(visit(&saved, &mut memory, &settings, 2), Next::Tick);
}

/// The short way for a block without liquid does the same as a whole tick.
#[test]
fn passing_a_block_is_a_tick() {
    let settings = Settings { per_move: 2, range: 1, ..Settings::DEFAULT };
    let (mut saved, mut memory) = placed();
    saved.insert("energy".into(), Tag::Int(10_000));
    visit(&saved, &mut memory, &settings, 0);
    let (mut other, mut other_memory) = (saved.clone(), memory.clone());
    // Past the end it sleeps, see `visit`.
    while saved.get(&"range".into()) != Some(&Tag::Int(2)) {
        pass(&mut saved, &mut memory, PUMP, &settings, -64);
        let mut pump = Pump::read(&other, &other_memory);
        pump.tick(PUMP, &settings, LIMITS, true, &mut Land::default());
        pump.write(&mut other, &mut other_memory);
        assert_eq!((&saved, &memory), (&other, &other_memory));
    }
}

/// The limits are those of when the pump was placed or loaded.
#[test]
fn new_limits_count_after_loading() {
    let (saved, mut memory) = placed();
    visit(&saved, &mut memory, &Settings::DEFAULT, 0);
    let bigger = Settings { tank: 64_000, energy: 1, ..Settings::DEFAULT };
    assert_eq!(limits(&memory, &bigger), LIMITS);
    assert_eq!(limits(&[], &bigger), Limits { tank: 64_000, energy: 1 });
}

#[test]
fn a_bucket_fits_when_exactly_that_much_is_free() {
    let mut pump = pump(1000);
    pump.tank = water(31_000);
    assert!(pump.has_room(LIMITS));
    pump.tank = water(31_001);
    assert!(!pump.has_room(LIMITS));
}

#[test]
fn passing_costs_no_more_than_there_is() {
    // The most a pump can hold is less than a look costs, because the setting went down.
    let settings = Settings { per_move: 50, ..Settings::DEFAULT };
    for (held, most, left) in [(200, 32_000, 150), (20, 32_000, 0), (200, 30, 170)] {
        let (mut saved, mut memory) = placed();
        saved.insert("energy".into(), Tag::Int(held));
        visit(&saved, &mut memory, &settings, 0);
        memory[slot::ENERGY] = most;
        pass(&mut saved, &mut memory, PUMP, &settings, -64);
        assert_eq!(saved.get(&"energy".into()), Some(&Tag::Int(left)), "{held} of {most}");
    }
}

/// The settings said something else when the pump was placed.
#[test]
fn a_free_pump_is_filled_up_to_its_own_limit() {
    let settings = Settings { use_energy: false, energy: 50, ..Settings::DEFAULT };
    let mut pump = pump(10);
    pump.tick(PUMP, &settings, LIMITS, false, &mut Land::default());
    assert_eq!(pump.energy, 32_000);
}

#[test]
fn a_waiting_pump_gets_its_free_power_at_once() {
    let (mut saved, mut memory) = placed();
    saved.insert("energy".into(), Tag::Int(5000));
    assert_eq!(visit(&saved, &mut memory, &Settings::DEFAULT, 0), Next::Look);
    let free = Settings { use_energy: false, ..Settings::DEFAULT };
    assert_eq!(visit(&saved, &mut memory, &free, 1), Next::Tick);
}

/// What is saved has only 12 bits for the height.
#[test]
fn a_height_that_does_not_fit_is_remembered() {
    let (mut saved, mut memory) = placed();
    visit(&saved, &mut memory, &Settings::DEFAULT, 0);
    let mut high = pump(10);
    high.scan.at = Some([10, 3000, -3]);
    high.write(&mut saved, &mut memory);
    assert_eq!(Pump::read(&saved, &memory).scan.at, Some([10, 3000, -3]));
}

#[test]
fn it_is_written_when_anything_says_something_else() {
    let (mut saved, mut memory) = placed();
    visit(&saved, &mut memory, &Settings::DEFAULT, 0);
    let mut held = pump(10);
    held.tank = water(5);
    held.write(&mut saved, &mut memory);
    assert!(held.is_written(&held, &saved, &memory));
    assert!(!held.is_written(&pump(10), &saved, &memory), "it changed in this tick");
    let mut strange = saved.clone();
    strange.insert("energy".into(), Tag::Double(10f64.to_bits()));
    assert!(!held.is_written(&held, &strange, &memory), "a command wrote another kind of number");
    memory[slot::COUNT] = 6;
    assert!(!held.is_written(&held, &saved, &memory), "another block took some");
}
