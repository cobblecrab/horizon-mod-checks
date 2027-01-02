//! What a pump knows and does, free of the game's own types so that it can be tested: `PumpBlockEntity` and `PumpState` of
//! the original.
use std::collections::BTreeMap;
use std::sync::LazyLock;

use mod_api::{Compound, Tag};

use crate::settings::Settings;

pub type Pos = [i32; 3];

pub const BUCKET: i32 = 1000;
pub const WATER: &str = "minecraft:water";

/// Where the pump is on its way down through one column after the other, in growing squares around itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scan {
    /// The block it looked at last.
    pub at: Option<Pos>,
    /// -1 is the column right below the pump, 0 the eight around it, and so on.
    pub range: i32,
    /// The next column of that square.
    pub column: i32,
}

impl Scan {
    pub const START: Self = Self { at: None, range: -1, column: 0 };

    /// Goes on to the next block. False when there is none left, and then `at` stays where it was.
    pub fn step(&mut self, pump: Pos, lowest: i32, most: i32) -> bool {
        match self.at {
            // Not `!=` as in the original: from the lowest layer it would then go down below the world for good.
            Some([x, y, z]) if y > lowest => self.at = Some([x, y.wrapping_sub(1), z]),
            _ => {
                if self.column >= self.columns() {
                    self.range = self.range.wrapping_add(1);
                    self.column = 0;
                    if self.range > most {
                        return false;
                    }
                }
                self.at = Some(self.top_of(pump, self.column));
                self.column = self.column.wrapping_add(1);
            }
        }
        true
    }

    fn columns(self) -> i32 {
        if self.range == -1 { 1 } else { self.range.wrapping_mul(8).wrapping_add(8) }
    }

    /// The square goes along the north side to the east, down the east side, back along the south side and up the west side.
    fn top_of(self, [x, y, z]: Pos, column: i32) -> Pos {
        let from = |dx: i32, dz: i32| [x.wrapping_add(dx), y.wrapping_sub(1), z.wrapping_add(dz)];
        if self.range == -1 {
            return from(0, 0);
        }
        let edge = self.range.wrapping_add(1);
        let (long, short) = (edge.wrapping_mul(2).wrapping_add(1), edge.wrapping_mul(2).wrapping_sub(1));
        let mut column = column;
        if column < long {
            return from(column.wrapping_sub(edge), edge.wrapping_neg());
        }
        column = column.wrapping_sub(long);
        if column < short {
            return from(edge, column.wrapping_sub(edge).wrapping_add(1));
        }
        column = column.wrapping_sub(short);
        if column < long {
            return from(edge.wrapping_sub(column), edge);
        }
        column = column.wrapping_sub(long);
        from(edge.wrapping_neg(), edge.wrapping_sub(1).wrapping_sub(column))
    }
}

/// A fluid with its components, as a tank saves it, without how much.
#[derive(Clone, Debug, PartialEq)]
pub struct Liquid {
    pub id: String,
    pub components: Compound,
}

/// What a pump holds and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Pump {
    pub energy: i32,
    /// Never 0 of something.
    pub tank: Option<(Liquid, i32)>,
    pub scan: Scan,
}

/// What a pump can hold: the settings from when it was placed or loaded. The original asks only once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub tank: i32,
    pub energy: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Done,
    Redstone,
    Energy,
    Full,
    Working,
}

impl State {
    pub fn key(self) -> &'static str {
        match self {
            Self::Done => "block.rangedpumps.pump.state.done",
            Self::Redstone => "block.rangedpumps.pump.state.redstone",
            Self::Energy => "block.rangedpumps.pump.state.energy",
            Self::Full => "block.rangedpumps.pump.state.full",
            Self::Working => "block.rangedpumps.pump.state.working",
        }
    }
}

/// What the block at a place is to a pump.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Source(Liquid),
    Nothing,
    /// It lies in the land of another thread, which was asked to take it and tells later.
    Later,
}

/// The land around the pump.
pub trait World {
    /// Whether redstone reaches the pump.
    fn powered(&mut self) -> bool;
    /// The lowest layer of blocks.
    fn lowest(&mut self) -> i32;
    /// How many blocks beside the pump have something to do with fluids, also those that take none.
    fn tanks(&mut self) -> i32;
    /// Offers up to `amount` to one of those: how much it took.
    fn give(&mut self, tank: i32, liquid: &Liquid, amount: i32) -> i32;
    /// What is at `pos`. `holds` and `fits`: what is in the tank, and whether a bucket more goes in.
    fn look(&mut self, pos: Pos, holds: Option<&Liquid>, fits: bool) -> Found;
    /// Takes the source at `pos` away, and puts the block from the settings there if that's on.
    fn take(&mut self, pos: Pos);
}

impl Pump {
    pub fn amount(&self) -> i32 {
        self.tank.as_ref().map_or(0, |(_, amount)| *amount)
    }

    pub fn state(&self, settings: &Settings, powered: impl FnOnce() -> bool) -> State {
        if self.scan.range > settings.range {
            State::Done
        } else if powered() {
            State::Redstone
        } else if self.energy == 0 {
            State::Energy
        } else if self.amount() > settings.tank - BUCKET {
            State::Full
        } else {
            State::Working
        }
    }

    /// One tick. `moves`: whether it's time for the next block. True when another thread was asked to take a source.
    pub fn tick(&mut self, pos: Pos, settings: &Settings, limits: Limits, moves: bool, world: &mut impl World) -> bool {
        if !settings.use_energy {
            self.energy += (limits.energy - self.energy).max(0);
        }
        self.fill_neighbours(world);
        if !moves || self.state(settings, || world.powered()) != State::Working {
            return false;
        }
        if !self.scan.step(pos, world.lowest(), settings.range) {
            return false;
        }
        self.spend(settings.per_move, limits);
        let Some(at) = self.scan.at else { return false };
        let fits = self.has_room(limits);
        match world.look(at, self.tank.as_ref().map(|(liquid, _)| liquid), fits) {
            Found::Source(liquid) => {
                if takes(self.tank.as_ref().map(|(liquid, _)| liquid), fits, &liquid) {
                    world.take(at);
                    self.took(liquid, settings, limits);
                }
                false
            }
            Found::Nothing => false,
            Found::Later => true,
        }
    }

    /// A bucket goes in the tank.
    pub fn took(&mut self, liquid: Liquid, settings: &Settings, limits: Limits) {
        self.tank = Some((liquid, self.amount() + BUCKET));
        self.spend(settings.per_drain, limits);
    }

    pub fn has_room(&self, limits: Limits) -> bool {
        limits.tank - self.amount() >= BUCKET
    }

    fn spend(&mut self, energy: i32, limits: Limits) {
        self.energy -= energy.min(limits.energy).min(self.energy);
    }

    /// Everybody beside the pump is offered the same share. What one doesn't take isn't offered to the next.
    fn fill_neighbours(&mut self, world: &mut impl World) {
        let Some((liquid, amount)) = &mut self.tank else { return };
        let tanks = world.tanks();
        if tanks == 0 {
            return;
        }
        // The original counts with floats, which know big numbers only roughly.
        let share = (*amount as f32 / tanks as f32).floor() as i32;
        for tank in 0..tanks {
            let share = share.min(*amount);
            if share > 0 {
                *amount -= world.give(tank, liquid, share).clamp(0, share);
            }
        }
        if *amount == 0 {
            self.tank = None;
        }
    }
}

/// Whether a bucket of `liquid` goes in a tank that `holds` something.
pub fn takes(holds: Option<&Liquid>, fits: bool, liquid: &Liquid) -> bool {
    fits && holds.is_none_or(|holds| holds == liquid)
}

/// The type of the names in saved data, which the modding API uses without giving it a name.
trait Named {
    type Name;
}
impl<K, V> Named for BTreeMap<K, V> {
    type Name = K;
}
type Name = <Compound as Named>::Name;

struct Keys {
    energy: Name,
    stacks: Name,
    at: Name,
    range: Name,
    column: Name,
    id: Name,
    amount: Name,
    components: Name,
    water: Tag,
}

/// Making these again for each look would cost more than the look.
static KEYS: LazyLock<Keys> = LazyLock::new(|| Keys {
    energy: "energy".into(),
    stacks: "stacks".into(),
    at: "currentPos".into(),
    range: "range".into(),
    column: "columnIndex".into(),
    id: "id".into(),
    amount: "amount".into(),
    components: "components".into(),
    water: Tag::String(WATER.into()),
});

/// Any number, as Java's `intValue` and `longValue` read one.
fn whole(tag: Option<&Tag>) -> Option<i32> {
    match tag? {
        Tag::Float(bits) => Some(f32::from_bits(*bits).floor() as i32),
        Tag::Double(bits) => Some(f64::from_bits(*bits).floor() as i32),
        tag => long(Some(tag)).map(|number| number as i32),
    }
}

fn long(tag: Option<&Tag>) -> Option<i64> {
    Some(match tag? {
        Tag::Byte(number) => i64::from(*number),
        Tag::Short(number) => i64::from(*number),
        Tag::Int(number) => i64::from(*number),
        Tag::Long(number) => *number,
        Tag::Float(bits) => f32::from_bits(*bits) as i64,
        Tag::Double(bits) => f64::from_bits(*bits).floor() as i64,
        _ => return None,
    })
}

/// What the saved data says of the tank. None when it says nothing that can be read.
fn tank_of(saved: &Compound) -> Option<Option<(Liquid, i32)>> {
    let Some(Tag::List(stacks)) = saved.get(&KEYS.stacks) else { return None };
    let stack = match stacks.first() {
        None => return Some(None),
        Some(Tag::Compound(stack)) if stack.is_empty() => return Some(None),
        Some(Tag::Compound(stack)) => stack,
        Some(_) => return None,
    };
    let Some(Tag::String(id)) = stack.get(&KEYS.id) else { return None };
    let amount = whole(stack.get(&KEYS.amount)).filter(|amount| *amount > 0)?;
    let components = match stack.get(&KEYS.components) {
        Some(Tag::Compound(components)) => components.clone(),
        _ => Compound::new(),
    };
    Some(Some((Liquid { id: id.to_string_lossy(), components }, amount)))
}

/// The `stacks` of a tank as it's saved.
pub fn stacks(tank: Option<&(Liquid, i32)>) -> Tag {
    let stack = tank.map_or_else(Compound::new, |(liquid, amount)| {
        let mut stack = Compound::from([
            (KEYS.id.clone(), Tag::String(liquid.id.as_str().into())),
            (KEYS.amount.clone(), Tag::Int(*amount)),
        ]);
        if !liquid.components.is_empty() {
            stack.insert(KEYS.components.clone(), Tag::Compound(liquid.components.clone()));
        }
        stack
    });
    Tag::List(vec![Tag::Compound(stack)])
}

/// `BlockPos.asLong`: 26 bits for x and z, 12 for the height.
fn pack([x, y, z]: Pos) -> i64 {
    (i64::from(x) & 0x3FF_FFFF) << 38 | (i64::from(z) & 0x3FF_FFFF) << 12 | i64::from(y) & 0xFFF
}

fn unpack(at: i64) -> Pos {
    [(at >> 38) as i32, (at << 52 >> 52) as i32, (at << 26 >> 38) as i32]
}

/// What a pump remembers until it's unloaded, as fields that the original doesn't save. Horizon keeps these numbers with the
/// block and saves them nowhere.
pub mod slot {
    /// How often it ticked.
    pub const TICKS: usize = 0;
    /// 1 while it sleeps, and the game time when that began.
    pub const SLEEPS: usize = 1;
    pub const SLEEPS_SINCE: usize = 2;
    pub const TANK: usize = 3;
    pub const ENERGY: usize = 4;
    /// 1 and the number that `settings::block` has for the block to replace liquids with, once it was found.
    pub const REPLACEMENT: usize = 5;
    /// 1 while another thread takes a source for it.
    pub const WAITS: usize = 6;
    /// 1 when it only waits for the time of its next look: its tank is empty. Whoever fills it sets this
    /// back to 0.
    pub const WAITS_FOR_TIME: usize = 7;
    /// 1 and the place it looked at last. What is saved has room for heights up to 2047 only.
    pub const LOOKED: usize = 8;
    pub const COUNT: usize = 12;
    // After these: how much is in the tank, and the name of the fluid.
}

pub struct Memory<'a>(pub &'a mut Vec<i32>);

impl Memory<'_> {
    /// The number of the tick that runs now.
    pub fn tick(&self) -> i32 {
        self.0[slot::TICKS].wrapping_sub(1)
    }
    /// The block that this pump puts in place of liquids: once it found one, it stays with that.
    pub fn replacement(&self) -> Option<usize> {
        (self.0[slot::REPLACEMENT] as usize).checked_sub(1)
    }
    pub fn set_replacement(&mut self, block: usize) {
        self.0[slot::REPLACEMENT] = block as i32 + 1;
    }
    pub fn waits(&self) -> bool {
        self.0[slot::WAITS] == 1
    }
    pub fn set_waits(&mut self, waits: bool) {
        self.0[slot::WAITS] = i32::from(waits);
    }
}

pub fn limits(memory: &[i32], settings: &Settings) -> Limits {
    match (memory.get(slot::TANK), memory.get(slot::ENERGY)) {
        (Some(&tank), Some(&energy)) => Limits { tank, energy },
        _ => Limits { tank: settings.tank, energy: settings.energy },
    }
}

fn remembered(memory: &[i32]) -> Option<Pos> {
    match memory.get(slot::LOOKED..slot::COUNT) {
        Some([1, x, y, z]) => Some([*x, *y, *z]),
        _ => None,
    }
}

/// The tank as it was when the pump last wrote it.
fn remembered_tank(memory: &[i32]) -> Option<(Liquid, i32)> {
    let [amount, id @ ..] = memory.get(slot::COUNT..)? else { return None };
    let id: Vec<u16> = id.iter().map(|unit| *unit as u16).collect();
    Some((Liquid { id: String::from_utf16_lossy(&id), components: Compound::new() }, *amount))
}

pub fn is_time(tick: i32, settings: &Settings) -> bool {
    settings.speed == 0 || tick.wrapping_rem(settings.speed) == 0
}

impl Pump {
    /// What the saved data has no word about stays as it was, as in Java.
    pub fn read(saved: &Compound, memory: &[i32]) -> Self {
        let whole = |key, or: i32| whole(saved.get(key)).unwrap_or(or);
        let old = remembered(memory);
        let at = match long(saved.get(&KEYS.at)) {
            Some(at) => old.filter(|old| pack(*old) == at).or_else(|| Some(unpack(at))),
            None => old,
        };
        Self {
            energy: whole(&KEYS.energy, 0).max(0),
            tank: tank_of(saved).unwrap_or_else(|| remembered_tank(memory)),
            scan: Scan { at, range: whole(&KEYS.range, -1), column: whole(&KEYS.column, 0) },
        }
    }

    /// Whether what is saved and remembered says exactly this. `before`: what `read` made of it.
    pub fn is_written(&self, before: &Self, saved: &Compound, memory: &[i32]) -> bool {
        self == before
            && memory.get(slot::COUNT).copied().unwrap_or(0) == self.amount()
            && self.scan.at == remembered(memory)
            && is_tidy(saved)
    }

    pub fn write(&self, saved: &mut Compound, memory: &mut Vec<i32>) {
        saved.insert(KEYS.energy.clone(), Tag::Int(self.energy));
        saved.insert(KEYS.stacks.clone(), stacks(self.tank.as_ref()));
        saved.insert(KEYS.range.clone(), Tag::Int(self.scan.range));
        saved.insert(KEYS.column.clone(), Tag::Int(self.scan.column));
        memory.truncate(slot::COUNT);
        if let Some(at) = self.scan.at {
            saved.insert(KEYS.at.clone(), Tag::Long(pack(at)));
            memory[slot::LOOKED..].copy_from_slice(&[1, at[0], at[1], at[2]]);
        }
        if let Some((liquid, amount)) = &self.tank {
            memory.push(*amount);
            memory.extend(liquid.id.encode_utf16().map(i32::from));
        }
        // Java forgets what it doesn't know. A name with a `:` may be another mod's.
        if saved.len() > KNOWN {
            saved.retain(|key, _| may_stay(key));
        }
    }
}

/// How many names of its own a pump saves, without the place it looked at, which isn't there at first.
const KNOWN: usize = 4;

fn is_ours(key: &Name) -> bool {
    [&KEYS.energy, &KEYS.stacks, &KEYS.at, &KEYS.range, &KEYS.column].contains(&key)
}

fn may_stay(key: &Name) -> bool {
    is_ours(key) || *key == KEYS.components || key.to_string_lossy().contains(':')
}

/// Whether the saved data is as the pump itself writes it, and not as a command left it.
fn is_tidy(saved: &Compound) -> bool {
    let whole = |key| matches!(saved.get(key), Some(Tag::Int(_)));
    let at = saved.get(&KEYS.at);
    whole(&KEYS.energy)
        && whole(&KEYS.range)
        && whole(&KEYS.column)
        && at.is_none_or(|at| matches!(at, Tag::Long(_)))
        && matches!(saved.get(&KEYS.stacks), Some(Tag::List(stacks)) if matches!(stacks.first(), Some(Tag::Compound(_))))
        && (saved.len() == KNOWN + usize::from(at.is_some()) || saved.keys().all(may_stay))
}

/// The block a pump will look at when it moves now, if it does.
pub fn next(saved: &Compound, memory: &[i32], pump: Pos, settings: &Settings, lowest: i32) -> Option<Pos> {
    let whole = |key, or| whole(saved.get(key)).unwrap_or(or);
    let mut scan = Scan { at: remembered(memory), range: whole(&KEYS.range, -1), column: whole(&KEYS.column, 0) };
    scan.step(pump, lowest, settings.range).then_some(scan.at).flatten()
}

/// Whether there is water in the tank, by what is saved.
pub fn holds_water(saved: &Compound) -> bool {
    matches!(saved.get(&KEYS.stacks), Some(Tag::List(stacks))
        if matches!(stacks.first(), Some(Tag::Compound(stack)) if stack.get(&KEYS.id) == Some(&KEYS.water)))
}

/// Moves on to the next block, in which nothing is to be taken: the same as a whole tick with an empty tank, but only the
/// numbers change. Most looks of a pump are like this.
pub fn pass(saved: &mut Compound, memory: &mut [i32], pump: Pos, settings: &Settings, lowest: i32) {
    let number = |key| match saved.get(key) {
        Some(Tag::Int(number)) => *number,
        _ => 0,
    };
    let (energy, range, column) = (number(&KEYS.energy), number(&KEYS.range), number(&KEYS.column));
    let mut scan = Scan { at: remembered(memory), range, column };
    let moved = scan.step(pump, lowest, settings.range);
    let mut change = |key: &Name, to: Tag| match saved.get_mut(key) {
        Some(tag) => *tag = to,
        None => drop(saved.insert(key.clone(), to)),
    };
    if (scan.range, scan.column) != (range, column) {
        change(&KEYS.range, Tag::Int(scan.range));
        change(&KEYS.column, Tag::Int(scan.column));
    }
    if let Some([x, y, z]) = scan.at.filter(|_| moved) {
        change(&KEYS.at, Tag::Long(pack([x, y, z])));
        memory[slot::LOOKED..slot::COUNT].copy_from_slice(&[1, x, y, z]);
        let costs = settings.per_move.min(memory[slot::ENERGY]).min(energy);
        if costs > 0 {
            change(&KEYS.energy, Tag::Int(energy - costs));
        }
    }
}

/// What the next tick of a pump needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    Tick,
    /// Its tank is empty: only the next block matters, and redstone.
    Look,
    /// It isn't time for the next block, and there is something in its tank: only who stands beside it matters.
    Give,
    /// Nothing happens in this one.
    Skip,
    /// Nothing happens until something changes.
    Sleep,
}

/// What a pump remembers when it's placed or loaded.
fn start(saved: &Compound, memory: &mut Vec<i32>, settings: &Settings) {
    if memory.len() >= slot::COUNT {
        return;
    }
    *memory = vec![0; slot::COUNT];
    memory[slot::TANK] = settings.tank;
    memory[slot::ENERGY] = settings.energy;
    if let Some(at) = long(saved.get(&KEYS.at)) {
        let [x, y, z] = unpack(at);
        memory[slot::LOOKED..].copy_from_slice(&[1, x, y, z]);
    }
}

/// A command wrote in the saved data: from then on it says what the pump understood, as in Java.
pub fn understand(saved: &mut Compound, memory: &mut Vec<i32>, settings: &Settings) {
    start(saved, memory, settings);
    memory[slot::WAITS_FOR_TIME] = 0;
    Pump::read(saved, memory).write(saved, memory);
}

/// Counts the tick that comes now, and says whether anything can happen in it. This is asked for every pump in every tick, so
/// it reads and changes only numbers.
pub fn visit(saved: &Compound, memory: &mut Vec<i32>, settings: &Settings, now: i64) -> Next {
    start(saved, memory, settings);
    if memory[slot::SLEEPS] == 1 {
        let missed = (now as i32).wrapping_sub(memory[slot::SLEEPS_SINCE]).wrapping_sub(1);
        memory[slot::TICKS] = memory[slot::TICKS].wrapping_add(missed);
        memory[slot::SLEEPS] = 0;
    }
    let tick = memory[slot::TICKS];
    memory[slot::TICKS] = tick.wrapping_add(1);
    if memory[slot::WAITS_FOR_TIME] == 1 && settings.use_energy && !is_time(tick, settings) {
        return Next::Skip;
    }
    memory[slot::WAITS_FOR_TIME] = 0;
    if memory[slot::WAITS] == 1 || !is_tidy(saved) {
        return Next::Tick;
    }
    let whole = |key| match saved.get(key) {
        Some(Tag::Int(number)) => *number,
        _ => 0,
    };
    let energy = whole(&KEYS.energy);
    let stack = match saved.get(&KEYS.stacks) {
        Some(Tag::List(stacks)) => match stacks.first() {
            Some(Tag::Compound(stack)) => stack,
            _ => return Next::Tick,
        },
        _ => return Next::Tick,
    };
    if energy < 0 || !settings.use_energy && energy < memory[slot::ENERGY] {
        return Next::Tick;
    }
    if !stack.is_empty() {
        // Not when somebody else changed how much is in it: that has to be written down. The first tick also asks what
        // another thread took before the pump was loaded.
        let is_known = matches!((stack.get(&KEYS.amount), memory.get(slot::COUNT)), (Some(Tag::Int(is)), Some(was)) if is == was);
        return if is_known && tick != 0 && !is_time(tick, settings) { Next::Give } else { Next::Tick };
    }
    if energy == 0 || whole(&KEYS.range) > settings.range {
        memory[slot::SLEEPS] = 1;
        memory[slot::SLEEPS_SINCE] = now as i32;
        return Next::Sleep;
    }
    if is_time(tick, settings) {
        // It may find a source, and then it hands that on in the very next tick.
        return Next::Look;
    }
    memory[slot::WAITS_FOR_TIME] = 1;
    Next::Skip
}

#[cfg(test)]
mod tests;
