//! Power in a machine, kept as NeoForge's `SimpleEnergyHandler` does: one whole number, saved as `energy`. The same file
//! is in every mod with such a machine.
//!
//! Horizon's own buffer (`block_energy`) has one capacity for all blocks of a kind, fixed when the game starts. In most
//! mods it is a setting that each machine reads for itself, so this asks for it, machine by machine. Horizon's buffer lies
//! beneath, without limits: nothing writes faster, and it is put back when a transaction fails.
use std::cell::Cell;

use mod_api::{
    BlockEntityTypeKey, BlockKey, BlockSide, Capability, Compound, ENERGY, EnergyHandler, ModEnergyBuffer, Registrar,
    ServerHost, Tag, Transaction,
};

/// What others may do with a machine's power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub capacity: u32,
    /// The most that goes in and comes out in one call. 0: nobody can.
    pub insert: u32,
    pub extract: u32,
}

/// Lets others reach the power of `block`, from every side and from none, within what `limits` says for that machine.
/// `moved` is told how much there is when they put power in or took it out, within their transaction: for what a screen shows of it, which
/// would be one tick late when it waits for the machine's own tick.
pub fn offer(
    registrar: &mut dyn Registrar,
    block: &BlockKey,
    kind: &BlockEntityTypeKey,
    limits: fn(&mut dyn ServerHost, BlockSide) -> Limits,
    moved: fn(&mut dyn ServerHost, BlockSide, u32),
) {
    let most = i32::MAX;
    let [insert_faces, extract_faces] = [[true; 6]; 2];
    registrar.block_energy(
        block,
        ModEnergyBuffer { capacity: most, max_insert: most, max_extract: most, insert_faces, extract_faces },
    );
    registrar.block_entity_capability_before_game(&ENERGY, kind, move |host, at| {
        // Asked by `own`: the next one to answer is Horizon's buffer.
        if BENEATH.get() {
            return None;
        }
        let limits = limits(host, at);
        Some(Box::new(Limited { store: own(host, at)?, limits, at, moved }))
    });
}

thread_local! {
    static BENEATH: Cell<bool> = const { Cell::new(false) };
}

/// A machine's power without its limits, for the machine itself: `put` and `take` use it. There is none while the machine
/// has its own tick, because it's out of the world then: that's what `put_in` and `take_out` are for.
pub fn own(host: &mut dyn ServerHost, at: BlockSide) -> Option<Capability<dyn EnergyHandler>> {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            BENEATH.set(self.0);
        }
    }
    let _back = Back(BENEATH.replace(true));
    at.level.capability(host, &ENERGY, at.pos, at.side)
}

struct Limited {
    store: Capability<dyn EnergyHandler>,
    limits: Limits,
    at: BlockSide,
    moved: fn(&mut dyn ServerHost, BlockSide, u32),
}

impl Limited {
    fn told(&self, host: &mut dyn ServerHost, amount: u32) -> u32 {
        if amount > 0 {
            let held = self.store.amount(host);
            (self.moved)(host, self.at, held);
        }
        amount
    }
}

impl EnergyHandler for Limited {
    fn amount(&self, host: &mut dyn ServerHost) -> u32 {
        self.store.amount(host)
    }
    fn capacity(&self, _: &mut dyn ServerHost) -> u32 {
        self.limits.capacity
    }
    fn insert(&self, host: &mut dyn ServerHost, tx: &Transaction, amount: u32) -> u32 {
        match room(self.store.amount(host), self.limits.capacity).min(amount).min(self.limits.insert) {
            0 => 0,
            fits => {
                let went = self.store.insert(host, tx, fits);
                self.told(host, went)
            }
        }
    }
    fn extract(&self, host: &mut dyn ServerHost, tx: &Transaction, amount: u32) -> u32 {
        match amount.min(self.limits.extract) {
            0 => 0,
            most => {
                let came = self.store.extract(host, tx, most);
                self.told(host, came)
            }
        }
    }
}

/// More than fits, such as after the setting went down, stays. Nothing is added to it.
fn room(held: u32, capacity: u32) -> u32 {
    capacity.saturating_sub(held)
}

/// The power in a machine's saved data. Below 0 counts as none.
pub fn held(saved: &Compound) -> u32 {
    whole(saved, "energy").and_then(|energy| u32::try_from(energy).ok()).unwrap_or(0)
}

/// `saved.get`, without making a word for the key first: a machine asks every tick.
pub fn find<'a>(saved: &'a Compound, key: &str) -> Option<&'a Tag> {
    saved.iter().find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16())).map(|(_, tag)| tag)
}

/// `ValueInput.getInt`: a command may have written another kind of number.
pub fn whole(saved: &Compound, key: &str) -> Option<i32> {
    match find(saved, key)? {
        Tag::Byte(number) => Some((*number).into()),
        Tag::Short(number) => Some((*number).into()),
        Tag::Int(number) => Some(*number),
        Tag::Long(number) => Some(*number as i32),
        Tag::Float(bits) => Some(f32::from_bits(*bits).floor() as i32),
        Tag::Double(bits) => Some(f64::from_bits(*bits).floor() as i32),
        _ => None,
    }
}

/// Puts up to `amount` in a machine's saved data, no more than fits: how much went in.
pub fn put_in(saved: &mut Compound, capacity: u32, amount: u32) -> u32 {
    let was = held(saved);
    let went = room(was, capacity).min(amount);
    if went > 0 {
        write(saved, was + went);
    }
    went
}

/// Takes up to `amount` out of a machine's saved data: how much came out.
pub fn take_out(saved: &mut Compound, amount: u32) -> u32 {
    let was = held(saved);
    let came = was.min(amount);
    if came > 0 {
        write(saved, was - came);
    }
    came
}

fn write(saved: &mut Compound, energy: u32) {
    saved.insert("energy".into(), Tag::Int(i32::try_from(energy).unwrap_or(i32::MAX)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(energy: i32) -> Compound {
        Compound::from([("energy".into(), Tag::Int(energy))])
    }

    #[test]
    fn power_goes_in_up_to_the_capacity() {
        for (was, capacity, amount, went, now) in [
            (0, 1000, 625, 625, 625),
            (900, 1000, 625, 100, 1000),
            (1000, 1000, 625, 0, 1000),
            (1500, 1000, 625, 0, 1500),
            (0, 0, 625, 0, 0),
            (-5, 1000, 625, 625, 625),
            (0, i32::MAX as u32, u32::MAX, i32::MAX as u32, i32::MAX as u32),
        ] {
            let mut saved = with(was);
            assert_eq!((put_in(&mut saved, capacity, amount), held(&saved)), (went, now), "{was} of {capacity}");
        }
        let mut new = Compound::new();
        assert_eq!((held(&new), put_in(&mut new, 10, 3), held(&new)), (0, 3, 3));
    }

    #[test]
    fn any_kind_of_number_counts() {
        for (tag, power) in [(Tag::Byte(5), 5), (Tag::Long(300), 300), (Tag::Double(7.9_f64.to_bits()), 7), (Tag::Int(-5), 0)] {
            assert_eq!(held(&Compound::from([("energy".into(), tag)])), power);
        }
        assert_eq!(held(&Compound::from([("energy".into(), Tag::String("9".into()))])), 0);
    }

    #[test]
    fn no_more_comes_out_than_there_is() {
        for (was, amount, came, now) in [(1000, 100, 100, 900), (60, 100, 60, 0), (0, 100, 0, 0), (-5, 100, 0, 0)] {
            let mut saved = with(was);
            assert_eq!((take_out(&mut saved, amount), held(&saved)), (came, now), "{was}");
        }
    }
}
