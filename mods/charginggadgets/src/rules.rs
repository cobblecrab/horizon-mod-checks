//! The station's rules, free of the game, so they can be tested.
use mod_api::{Compound, Tag};

use crate::energy_store::{find, held, put_in, whole};

/// The power one tick of burning gives. What doesn't fit is lost.
pub const PER_TICK: u32 = 625;
/// The most that goes into an item in one tick.
pub const TO_ITEM: u32 = 2500;
/// So many ticks a furnace burns on something for one tick of ours.
const FASTER: i32 = 50;

pub const FUEL: usize = 0;
pub const CHARGE: usize = 1;

/// What lies in the fuel slot.
pub trait Fuel {
    /// How many ticks a furnace burns on it. 0 or less: it doesn't.
    fn burn_time(&self) -> i32;
    /// One is used up. The last one may leave something behind.
    fn use_one(&mut self);
}

fn number(saved: &Compound, key: &str) -> i32 {
    whole(saved, key).unwrap_or(0)
}

/// The ticks left of what burns now, and how many it had. The first can be -1, as in the original.
pub fn fire(saved: &Compound) -> (i32, i32) {
    (number(saved, "counter"), number(saved, "maxburn"))
}

fn keep_fire(saved: &mut Compound, (left, all): (i32, i32)) {
    saved.insert("counter".into(), Tag::Int(left));
    saved.insert("maxburn".into(), Tag::Int(all));
}

/// Writes what a station saves as the original does: whole numbers, also while they are 0, and no power below 0. Whether
/// something wasn't so.
pub fn complete(saved: &mut Compound) -> bool {
    let power = i32::try_from(held(saved)).unwrap_or(i32::MAX);
    let numbers = [("energy", power), ("counter", number(saved, "counter")), ("maxburn", number(saved, "maxburn"))];
    let mut wrote = false;
    for (key, number) in numbers {
        if find(saved, key) != Some(&Tag::Int(number)) {
            saved.insert(key.into(), Tag::Int(number));
            wrote = true;
        }
    }
    wrote
}

/// `loadAdditional`: of the data a station is given it keeps what it knows, as whole numbers. False when the power is below 0:
/// the original stops there, and a new station's numbers stay 0.
pub fn load(data: &mut Compound) -> bool {
    const KNOWN: [&str; 9] = ["energy", "counter", "maxburn", "Items", "components", "id", "x", "y", "z"];
    let fine = whole(data, "energy").unwrap_or(0) >= 0;
    data.retain(|key, _| KNOWN.iter().any(|known| *key == (*known).into()));
    if !fine {
        data.insert("counter".into(), Tag::Int(0));
        data.insert("maxburn".into(), Tag::Int(0));
    }
    complete(data);
    fine
}

/// `tryBurn`. Whether something changed.
pub fn try_burn(saved: &mut Compound, capacity: u32, fuel: &mut dyn Fuel) -> bool {
    if held(saved) >= capacity {
        return false;
    }
    let mut fire = fire(saved);
    if fire.0 <= 0 && !light(&mut fire, fuel) {
        return false;
    }
    put_in(saved, capacity, PER_TICK);
    fire.0 -= 1;
    if fire.0 == 0 {
        fire.1 = 0;
        // The next one is used up at once, also when there is no room any more.
        light(&mut fire, fuel);
    }
    keep_fire(saved, fire);
    true
}

/// `initBurn`. What burns shorter than 50 ticks in a furnace gets 0, and so it lasts for the tick that lights it.
fn light(fire: &mut (i32, i32), fuel: &mut dyn Fuel) -> bool {
    let time = fuel.burn_time();
    if time <= 0 {
        return false;
    }
    fuel.use_one();
    *fire = (time / FASTER, time / FASTER);
    true
}

/// What a station did in an easy tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Easy {
    Burns,
    /// It can sleep.
    Rests,
}

/// The tick of a station that goes on burning what it has and charges nothing, which is most ticks of a busy one: the same as
/// `try_burn` and `shown`, without a copy of anything. So is the tick of one that is `empty`, has nothing in its slots, and
/// got power from outside. Nothing, and nothing done, when this tick needs the whole way.
pub fn easy(saved: &mut Compound, data: &mut [i32], empty: bool) -> Option<Easy> {
    let &mut [ref mut shown_power, _, ref mut shown_left, shown_all, capacity] = data else { return None };
    let [mut power, mut left, mut all] = [None, None, None];
    for (key, tag) in saved.iter_mut() {
        let Tag::Int(number) = tag else { continue };
        let place = match key.0.len() {
            6 if is(&key.0, b"energy") => &mut power,
            7 if is(&key.0, b"counter") => &mut left,
            7 if is(&key.0, b"maxburn") => &mut all,
            _ => continue,
        };
        *place = Some(number);
    }
    let (power, left, all) = (power?, left?, all?);
    if *power < 0 || *all != shown_all {
        return None;
    }
    if empty && *left <= 0 {
        (*shown_power, *shown_left) = (*power / 32, *left);
        return Some(Easy::Rests);
    }
    // In the last tick the next fuel is lit.
    if *left <= 1 || *power >= capacity {
        return None;
    }
    *power = power.saturating_add(PER_TICK as i32).min(capacity);
    *left -= 1;
    (*shown_power, *shown_left) = (*power / 32, *left);
    Some(Easy::Burns)
}

fn is(key: &[u16], word: &[u8]) -> bool {
    key.iter().zip(word).all(|(unit, letter)| *unit == u16::from(*letter))
}

/// Whether the next tick would change nothing: there is no room or nothing to burn, and nothing to charge or to charge
/// it with.
pub fn may_sleep(saved: &Compound, capacity: u32, burns: bool, charges: bool) -> bool {
    let full = held(saved) >= capacity;
    let out = fire(saved).0 <= 0 && !burns;
    (full || out) && (!charges || held(saved) == 0)
}

/// What the screen shows: the power and the room for it in parts of 32, and the fire. The last one is the whole
/// capacity, which no screen gets: it's what this station holds until it's loaded again.
pub fn shown(saved: &Compound, capacity: u32) -> [i32; 5] {
    let (left, all) = fire(saved);
    let whole = |number: u32| i32::try_from(number).unwrap_or(i32::MAX);
    [parts(held(saved)), whole(capacity) / 32, left, all, whole(capacity)]
}

/// The power as the screen gets it.
pub fn parts(held: u32) -> i32 {
    i32::try_from(held).unwrap_or(i32::MAX) / 32
}

/// `quickMoveStack` out of the station: what it changes in the player's 36 slots, the hotbar first. `moves` says whether
/// a stack may be put on another one.
pub fn give<S: Clone>(
    left: &mut u32,
    most: u32,
    slots: &[Option<S>],
    count: impl Fn(&S) -> u32,
    same: impl Fn(&S) -> bool,
) -> Vec<(usize, u32)> {
    let mut into = Vec::new();
    if most > 1 {
        for (at, slot) in slots.iter().enumerate() {
            let Some(there) = slot.as_ref().filter(|there| same(there)) else { continue };
            let fits = most.saturating_sub(count(there)).min(*left);
            if fits > 0 {
                into.push((at, count(there) + fits));
                *left -= fits;
            }
            if *left == 0 {
                return into;
            }
        }
    }
    if let Some(empty) = slots.iter().position(Option::is_none).filter(|_| *left > 0) {
        let fits = most.min(*left);
        into.push((empty, fits));
        *left -= fits;
    }
    into
}

/// A double-click with `have` of `most` on the pointer: what is left in each of `slots` it takes from, in that order. Stacks
/// that aren't full go first, as in every menu.
pub fn gather(mut have: u32, most: u32, slots: &[(usize, u32)]) -> Vec<(usize, u32)> {
    let mut from = Vec::new();
    for full in [false, true] {
        for &(slot, count) in slots.iter().filter(|(_, count)| (*count == most) == full) {
            let took = most.saturating_sub(have).min(count);
            if took > 0 {
                from.push((slot, count - took));
                have += took;
            }
        }
    }
    from
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stack of something that burns so long.
    struct Pile {
        time: i32,
        count: u32,
    }
    impl Fuel for Pile {
        fn burn_time(&self) -> i32 {
            if self.count > 0 { self.time } else { 0 }
        }
        fn use_one(&mut self) {
            self.count -= 1;
        }
    }
    fn pile(time: i32, count: u32) -> Pile {
        Pile { time, count }
    }
    fn station(energy: i32, counter: i32, maxburn: i32) -> Compound {
        let keys = [("energy", energy), ("counter", counter), ("maxburn", maxburn)];
        keys.into_iter().map(|(key, number)| (key.into(), Tag::Int(number))).collect()
    }
    fn after(saved: &Compound) -> (u32, i32, i32) {
        let (left, all) = fire(saved);
        (held(saved), left, all)
    }

    #[test]
    fn a_coal_gives_20000() {
        let (mut saved, mut coal) = (Compound::new(), pile(1600, 1));
        assert!(try_burn(&mut saved, 1_000_000, &mut coal));
        assert_eq!((after(&saved), coal.count), ((625, 31, 32), 0));
        for _ in 0..31 {
            assert!(try_burn(&mut saved, 1_000_000, &mut coal));
        }
        assert_eq!(after(&saved), (20_000, 0, 0));
        assert!(!try_burn(&mut saved, 1_000_000, &mut coal));
        assert_eq!(after(&saved), (20_000, 0, 0));
    }

    #[test]
    fn the_next_one_is_lit_in_the_last_tick() {
        let (mut saved, mut coal) = (station(0, 1, 32), pile(1600, 2));
        assert!(try_burn(&mut saved, 1_000_000, &mut coal));
        assert_eq!((after(&saved), coal.count), ((625, 32, 32), 1));
        // Also when that tick filled the station.
        let (mut saved, mut coal) = (station(999_999, 1, 32), pile(1600, 2));
        assert!(try_burn(&mut saved, 1_000_000, &mut coal));
        assert_eq!((after(&saved), coal.count), ((1_000_000, 32, 32), 1));
    }

    #[test]
    fn the_short_way_does_the_same() {
        let nothing = || pile(0, 0);
        for power in [0, 7, 999_000, 999_375, 999_376, 1_000_000, 2_000_000, -3] {
            for left in [-1, 0, 1, 2, 3, 32] {
                let start = station(power, left, 32);
                let mut data = shown(&start, 1_000_000);
                let (mut long, mut short) = (start.clone(), start.clone());
                let did = easy(&mut short, &mut data, false);
                if did.is_some() {
                    assert_eq!(did, Some(Easy::Burns));
                    assert!(try_burn(&mut long, 1_000_000, &mut nothing()));
                    assert_eq!((&short, data), (&long, shown(&long, 1_000_000)));
                } else {
                    assert_eq!(short, start);
                    assert!(left < 2 || !(0..1_000_000).contains(&power));
                }
                // An empty one that is out only shows the power that came in.
                let (mut short, mut data) = (start.clone(), shown(&station(7, left, 32), 1_000_000));
                if easy(&mut short, &mut data, true) == Some(Easy::Rests) {
                    let mut long = start.clone();
                    assert!(!try_burn(&mut long, 1_000_000, &mut nothing()));
                    assert_eq!((&short, data), (&long, shown(&long, 1_000_000)));
                    assert!(may_sleep(&short, 1_000_000, false, false));
                } else {
                    assert!(left > 0 || power < 0);
                }
            }
        }
        assert_eq!(easy(&mut station(5, 9, 32), &mut [], true), None);
        assert_eq!(easy(&mut Compound::new(), &mut [0, 31_250, 9, 32, 1_000_000], true), None);
    }

    #[test]
    fn a_full_station_waits() {
        for energy in [1000, 1001] {
            let (mut saved, mut coal) = (station(energy, 5, 32), pile(1600, 2));
            assert!(!try_burn(&mut saved, 1000, &mut coal));
            assert_eq!((after(&saved), coal.count), ((energy as u32, 5, 32), 2));
        }
        let mut coal = pile(1600, 2);
        assert!(!try_burn(&mut Compound::new(), 0, &mut coal));
        assert_eq!(coal.count, 2);
    }

    #[test]
    fn what_does_not_fit_is_lost() {
        let mut saved = station(999, 5, 32);
        assert!(try_burn(&mut saved, 1000, &mut pile(0, 0)));
        assert_eq!(after(&saved), (1000, 4, 32));
    }

    #[test]
    fn something_that_burns_short_goes_one_each_tick() {
        let (mut saved, mut short) = (Compound::new(), pile(49, 3));
        for left in [2, 1, 0] {
            assert!(try_burn(&mut saved, 1_000_000, &mut short));
            assert_eq!((fire(&saved), short.count), ((-1, 0), left));
        }
        assert!(!try_burn(&mut saved, 1_000_000, &mut short));
        assert_eq!(after(&saved), (1875, -1, 0));
        // 99 ticks is one of ours, and the next one is lit in the same tick.
        let (mut saved, mut short) = (Compound::new(), pile(99, 3));
        assert!(try_burn(&mut saved, 1_000_000, &mut short));
        assert_eq!((after(&saved), short.count), ((625, 1, 1), 1));
    }

    #[test]
    fn it_sleeps_only_when_nothing_can_happen() {
        for (energy, left, burns, charges, sleeps) in [
            (0, 0, false, false, true),
            (0, -1, false, false, true),
            (0, 0, false, true, true),
            (0, 0, true, false, false),
            (0, 3, false, false, false),
            (500, 0, false, false, true),
            (500, 0, false, true, false),
            (1000, 3, true, false, true),
            (1000, 3, true, true, false),
        ] {
            let saved = station(energy, left, 0);
            assert_eq!(may_sleep(&saved, 1000, burns, charges), sleeps, "{energy} {left} {burns} {charges}");
        }
    }

    #[test]
    fn the_screen_gets_parts_of_32() {
        assert_eq!(shown(&station(1_000_000, 7, 32), 1_000_000), [31_250, 31_250, 7, 32, 1_000_000]);
        assert_eq!(shown(&station(31, 0, 0), i32::MAX as u32), [0, 67_108_863, 0, 0, i32::MAX]);
    }

    #[test]
    fn a_new_station_saves_zeros() {
        let mut saved = Compound::new();
        assert!(complete(&mut saved));
        assert_eq!(saved, station(0, 0, 0));
        assert!(!complete(&mut saved));
    }

    #[test]
    fn a_stack_goes_to_its_own_kind_first_and_then_to_the_first_empty_slot() {
        let give = |mut left: u32, most: u32, slots: &[Option<u32>]| {
            let into = give(&mut left, most, slots, |count| *count, |_| true);
            (left, into)
        };
        assert_eq!(give(10, 64, &[None, Some(60), None, Some(1)]), (0, vec![(1, 64), (3, 7)]));
        assert_eq!(give(70, 64, &[Some(64), None, None]), (6, vec![(1, 64)]));
        assert_eq!(give(5, 64, &[Some(60)]), (1, vec![(0, 64)]));
        assert_eq!(give(1, 1, &[Some(1), None]), (0, vec![(1, 1)]));
        assert_eq!(give(5, 64, &[Some(64)]), (5, vec![]));
    }

    #[test]
    fn a_double_click_takes_from_full_stacks_last() {
        assert_eq!(gather(30, 64, &[(0, 64), (1, 25), (2, 20)]), [(1, 0), (2, 11)]);
        assert_eq!(gather(1, 64, &[(0, 64), (1, 25)]), [(1, 0), (0, 26)]);
        assert_eq!(gather(64, 64, &[(1, 25)]), []);
        assert_eq!(gather(5, 1, &[(1, 1)]), []);
    }

    #[test]
    fn a_station_keeps_only_what_it_knows() {
        let given = |energy: Tag| {
            let all = [("energy", energy), ("counter", Tag::Short(3)), ("LootTable", Tag::Int(1)), ("other", Tag::Int(1))];
            Compound::from(all.map(|(key, tag)| (key.into(), tag)))
        };
        let numbers = |energy, counter| {
            Compound::from([("energy", energy), ("counter", counter), ("maxburn", 0)].map(|(key, n)| (key.into(), Tag::Int(n))))
        };
        let mut data = given(Tag::Byte(5));
        assert!(load(&mut data));
        assert_eq!(data, numbers(5, 3));
        let mut data = given(Tag::Int(-5));
        assert!(!load(&mut data));
        assert_eq!(data, numbers(0, 0));
    }
}
