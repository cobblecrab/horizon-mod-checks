//! The rules of `pump.rs`, in the game.
use mod_api::{
    BlockSide, BlockState, BlockUpdateFlags, Capability, Components, Compound, Direction, FLUIDS, FluidIdentity,
    FluidResource, FluidStack, Host, HostBlockStates, HostFluidStates, HostTransaction, LevelRef, ResourceHandler, ServerHost, Text,
    Transaction,
};

use crate::errands::{self, Errand};
use crate::pump::{self, Found, Limits, Liquid, Memory, Pos, Pump, State, WATER, World};
use crate::{energy_store, settings};

/// A pump and the land around it.
pub struct Level<'a> {
    pub host: &'a mut dyn ServerHost,
    pub level: LevelRef,
    pub pump: Pos,
    /// The number that `settings::block` has for the block to put in place of liquids.
    pub replacement: Option<usize>,
    /// It took a source.
    pub took: bool,
    pub tanks: Vec<Tank>,
    pub around: Around,
}

/// What the loop over all machines sees at a glance.
#[derive(Clone, Copy, Default)]
pub struct Around {
    /// The next block lies in the land of another thread.
    pub elsewhere: bool,
    /// The sides with nothing but air, in the order of `SIDES`.
    pub air: [bool; 6],
}

/// In the order in which the original asks them.
pub const SIDES: [Direction; 6] =
    [Direction::Down, Direction::Up, Direction::North, Direction::South, Direction::West, Direction::East];

/// Something beside a pump that has to do with fluids.
pub struct Tank {
    handler: Capability<dyn ResourceHandler<FluidResource>>,
    at: Pos,
}

/// How much water a cauldron takes: all or nothing. Horizon 0342a42 also fills one by thirds, which the original's cauldrons
/// refuse, because a third of a bucket isn't a whole number.
fn cauldron_takes(block: &str, amount: i32) -> Option<i32> {
    match block {
        "minecraft:cauldron" => Some(if amount >= pump::BUCKET { pump::BUCKET } else { 0 }),
        "minecraft:water_cauldron" => Some(0),
        _ => None,
    }
}

/// Whether nobody beside the pump at `pos` takes any of its liquid, so that offering it would change nothing. When this isn't
/// sure it says no. `air`: the sides with nothing but air.
pub fn nobody_takes(host: &mut dyn ServerHost, level: LevelRef, pos: Pos, air: [bool; 6], is_water: bool) -> bool {
    SIDES.into_iter().zip(air).all(|(side, air)| {
        let at = beside(pos, side);
        air || level.block_state(host, at).is_some_and(|state| match state.block().id(host).as_str() {
            // It's full, whatever the pump holds.
            "minecraft:lava_cauldron" => true,
            block if is_water && block == "minecraft:water_cauldron" => true,
            _ => level.capability(host, &FLUIDS, at, Some(side.opposite())).is_none(),
        })
    })
}

pub fn beside([x, y, z]: Pos, side: Direction) -> Pos {
    let [dx, dy, dz] = side.normal();
    [x + dx, y + dy, z + dz]
}

fn warn(what: &str, error: impl std::fmt::Debug) {
    say!("[{}] {what}: {error:?}", crate::MOD_ID);
}

pub fn resource(host: &dyn Host, liquid: &Liquid) -> Option<FluidResource> {
    let components = (!liquid.components.is_empty()).then(|| Box::new(Components::from(liquid.components.clone())));
    let fluid = FluidIdentity::Resolved(host.fluid_key(&liquid.id)?);
    Some(FluidResource::of(&FluidStack { fluid, amount: 1, components }))
}

impl Level<'_> {
    fn put(&mut self, pos: Pos, state: BlockState) {
        let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
        if let Err(error) = self.level.set_block(self.host, pos, state, flags) {
            warn("couldn't set a block", error);
        }
    }

    /// The still liquid at `pos`, if that block is a liquid and nothing else: not a waterlogged block, a plant in water or a
    /// column of bubbles. Only the blocks of liquids have a `level` and can't be waterlogged while they hold a source.
    fn source(&mut self, pos: Pos) -> Option<Liquid> {
        let fluid = self.level.fluid_state(self.host, pos).filter(|fluid| fluid.is_source())?;
        let block = self.level.block_state(self.host, pos)?;
        let states = self.host.block_states();
        let has = |name| block.property(&states, name).ok().flatten();
        let is_liquid = has("level") == Some("0") && has("waterlogged").is_none();
        is_liquid.then(|| Liquid { id: fluid.fluid.id(self.host), components: Compound::new() })
    }
}

impl World for Level<'_> {
    fn powered(&mut self) -> bool {
        self.level.has_neighbor_signal(self.host, self.pump)
    }

    fn lowest(&mut self) -> i32 {
        self.level.height(self.host).map_or(0, |(lowest, _)| lowest)
    }

    fn tanks(&mut self) -> i32 {
        for (side, air) in SIDES.into_iter().zip(self.around.air) {
            if air {
                continue;
            }
            let at = beside(self.pump, side);
            let handler = self.level.capability(self.host, &FLUIDS, at, Some(side.opposite()));
            self.tanks.extend(handler.map(|handler| Tank { handler, at }));
        }
        self.tanks.len() as i32
    }

    fn give(&mut self, tank: i32, liquid: &Liquid, amount: i32) -> i32 {
        let Some(resource) = resource(self.host, liquid) else { return 0 };
        let Tank { handler, at } = &self.tanks[tank as usize];
        let block = (liquid.id == WATER).then(|| self.level.block_state(self.host, *at)).flatten();
        let amount = block.and_then(|block| cauldron_takes(&block.block().id(self.host), amount)).unwrap_or(amount);
        if amount == 0 {
            return 0;
        }
        let took = self.host.transaction(|host, tx| Ok::<_, ()>(handler.insert_any(host, tx, &resource, amount as u32)));
        took.map_or(0, |took| took as i32)
    }

    fn look(&mut self, pos: Pos, holds: Option<&Liquid>, fits: bool) -> Found {
        let [x, y, z] = pos;
        let is_inside = self.level.height(self.host).is_some_and(|(lowest, height)| (lowest..lowest + height).contains(&y));
        if !is_inside {
            return Found::Nothing;
        }
        if self.around.elsewhere {
            let (level, pump, replacement) = (self.level, self.pump, self.replacement);
            let errand = Errand { level, pump, at: pos, holds: holds.cloned(), fits, replacement };
            return if errands::ask(self.host, errand) { Found::Later } else { Found::Nothing };
        }
        // Java loads land, or makes it, as soon as anything looks at it.
        if !self.level.load_chunk(self.host, [x >> 4, z >> 4]) {
            return Found::Nothing;
        }
        self.source(pos).map_or(Found::Nothing, Found::Source)
    }

    fn take(&mut self, pos: Pos) {
        self.took = true;
        let [x, _, z] = pos;
        // The liquid beside it has to start to flow, also over a border of land that isn't loaded.
        for [x, z] in [[x - 1, z], [x + 1, z], [x, z - 1], [x, z + 1]] {
            if [x >> 4, z >> 4] != [pos[0] >> 4, pos[2] >> 4] {
                self.level.load_chunk(self.host, [x >> 4, z >> 4]);
            }
        }
        if let Some(air) = self.host.block_state_id("minecraft:air") {
            self.put(pos, air);
        }
        if let Some(state) = self.replacement.and_then(settings::block).and_then(|name| block_named(self.host, &name)) {
            self.put(pos, state);
        }
    }
}

/// The block that a setting names, as Java reads the name.
fn block_named(host: &dyn Host, name: &str) -> Option<BlockState> {
    let (space, path) = name.split_once(':').unwrap_or(("", name));
    let space = if space.is_empty() { "minecraft" } else { space };
    host.block_state_id(&format!("{space}:{path}"))
}

/// The number of the block to put in place of liquids. A pump stays with the first one that it used.
fn replacement(host: &dyn Host, memory: &Memory<'_>, settings: &settings::Settings) -> Option<usize> {
    if !settings.replace {
        return None;
    }
    if let Some(known) = memory.replacement() {
        return Some(known);
    }
    block_named(host, &settings::block(settings.block)?)?;
    Some(settings.block)
}

/// Whether redstone reaches the pump.
pub fn is_powered(host: &dyn Host, level: LevelRef, pos: Pos) -> bool {
    level.has_neighbor_signal(host, pos)
}

/// One tick of the pump at `pos`. False when nothing changed that is saved.
pub fn tick(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    around: Around,
    saved: &mut Compound,
    numbers: &mut Vec<i32>,
) -> bool {
    let settings = settings::get();
    let limits = pump::limits(numbers, &settings);
    let before = Pump::read(saved, numbers);
    let mut pump = known(host, before.clone());
    let mut memory = Memory(numbers);
    let time = memory.tick();
    let mut moves = pump::is_time(time, &settings);
    if memory.waits() || time == 0 {
        match errands::answer(level, pos, pump.scan.at) {
            errands::Answer::Here(Some((liquid, block))) => {
                // A pump that was loaded meanwhile has forgotten its block, as in the original.
                if let Some(block) = block.filter(|_| memory.waits() && memory.replacement().is_none()) {
                    memory.set_replacement(block);
                }
                if pump::takes(pump.tank.as_ref().map(|(held, _)| held), pump.has_room(limits), &liquid) {
                    pump.took(liquid, &settings, limits);
                }
                memory.set_waits(false);
            }
            errands::Answer::NotYet => {
                memory.set_waits(true);
                moves = false;
            }
            errands::Answer::Here(None) | errands::Answer::Unknown => memory.set_waits(false),
        }
    }
    // Only a pump that looks now can take something.
    let replacement = moves.then(|| replacement(host, &memory, &settings)).flatten();
    let mut land = Level { host, level, pump: pos, replacement, took: false, tanks: vec![], around };
    if pump.tick(pos, &settings, limits, moves, &mut land) {
        memory.set_waits(true);
    }
    if let Some(block) = replacement.filter(|_| land.took && memory.replacement().is_none()) {
        memory.set_replacement(block);
    }
    if pump.is_written(&before, saved, numbers) {
        return false;
    }
    pump.write(saved, numbers);
    true
}

/// A fluid of a mod that's gone is gone too, as in Java.
fn known(host: &dyn Host, mut pump: Pump) -> Pump {
    pump.tank = pump.tank.filter(|(liquid, _)| host.fluid_key(&liquid.id).is_some());
    pump
}

/// The two lines that a pump tells a player who uses it.
pub fn message(host: &mut dyn ServerHost, level: LevelRef, pos: Pos) -> Option<[Text; 2]> {
    let entity = host.block_entity(level, pos)?;
    let numbers = entity.data_slots(host).unwrap_or_default();
    let pump = known(host, Pump::read(&entity.data(host)?, &numbers));
    let settings = settings::get();
    let limits = pump::limits(&numbers, &settings);
    let state = pump.state(&settings, || level.has_neighbor_signal(host, pos));
    let number = |number: i32| Text::literal(number.to_string());
    let mut words = vec![];
    if state == State::Working {
        let [x, y, z] = pump.scan.at.unwrap_or(beside(pos, Direction::Down));
        words = [x, y, z, pump.scan.range, settings.range].map(number).to_vec();
    }
    let energy = [number(pump.energy), number(limits.energy)];
    let tank = match &pump.tank {
        None => Text::translate("block.rangedpumps.pump.state_empty", energy.to_vec()),
        Some((liquid, amount)) => {
            let fluid = host.fluid_key(&liquid.id).and_then(|fluid| host.fluid_states().type_properties(fluid));
            let name = Text::translate(fluid.map(|fluid| fluid.description_id).unwrap_or_default(), vec![]);
            let [held, most] = energy;
            Text::translate("block.rangedpumps.pump.state", vec![number(*amount), name, held, most])
        }
    };
    Some([Text::translate(state.key(), words), tank])
}

fn limits_at(host: &mut dyn ServerHost, at: BlockSide) -> Limits {
    let entity = host.block_entity(at.level, at.pos);
    let numbers = entity.and_then(|entity| entity.data_slots(host)).unwrap_or_default();
    pump::limits(&numbers, &settings::get())
}

/// Others can put power in, and can't take it out.
pub fn power(host: &mut dyn ServerHost, at: BlockSide) -> energy_store::Limits {
    let capacity = limits_at(host, at).energy as u32;
    energy_store::Limits { capacity, insert: capacity, extract: 0 }
}

/// The tank, for others: they can take liquid out. The original means to let nobody put any in, and forgot the way that names
/// the place in the tank. Horizon's own moves and NeoForge's don't use that way, but a mod can.
pub struct Outlet(pub BlockSide);

impl Outlet {
    fn held(&self, host: &dyn Host) -> Option<(Liquid, i32)> {
        let entity = host.block_entity(self.0.level, self.0.pos)?;
        let numbers = entity.data_slots(host).unwrap_or_default();
        known(host, Pump::read(&entity.data(host)?, &numbers)).tank
    }

    fn hold(&self, host: &mut dyn ServerHost, tank: Option<&(Liquid, i32)>) -> bool {
        let Some(entity) = host.block_entity(self.0.level, self.0.pos) else { return false };
        let mut numbers = entity.data_slots(host).unwrap_or_default();
        let changed = Compound::from([("stacks".into(), pump::stacks(tank))]);
        let is_held = matches!(entity.merge_data_quiet(host, changed), Ok(true));
        // Horizon makes the machine anew then, and forgets its numbers: how often it ticked, and what fits in it.
        if is_held && let Some(waits) = numbers.get_mut(pump::slot::WAITS_FOR_TIME) {
            *waits = 0;
            if let Err(error) = entity.set_data_slots(host, numbers) {
                warn("couldn't tell a pump of its liquid", error);
            }
        }
        is_held
    }
}

impl ResourceHandler<FluidResource> for Outlet {
    fn size(&self, _: &mut dyn ServerHost) -> usize {
        1
    }
    fn resource(&self, host: &mut dyn ServerHost, _: usize) -> Option<FluidResource> {
        let (liquid, _) = self.held(host)?;
        resource(host, &liquid)
    }
    fn amount(&self, host: &mut dyn ServerHost, _: usize) -> u32 {
        self.held(host).map_or(0, |(_, amount)| amount as u32)
    }
    fn capacity(&self, host: &mut dyn ServerHost, _: usize, _: &FluidResource) -> u32 {
        limits_at(host, self.0).tank as u32
    }
    fn insert_any(&self, _: &mut dyn ServerHost, _: &Transaction, _: &FluidResource, _: u32) -> u32 {
        0
    }
    fn insert(&self, host: &mut dyn ServerHost, _: &Transaction, _: usize, new: &FluidResource, most: u32) -> u32 {
        let (liquid, held) = match self.held(host) {
            Some((liquid, held)) if resource(host, &liquid).as_ref() == Some(new) => (liquid, held),
            Some(_) => return 0,
            None => {
                let FluidIdentity::Resolved(fluid) = new.fluid() else { return 0 };
                let components = new.to_stack(1).components.map(|components| Compound::from(&*components));
                (Liquid { id: fluid.id(host), components: components.unwrap_or_default() }, 0)
            }
        };
        let room = limits_at(host, self.0).tank.saturating_sub(held).max(0);
        let went = room.min(i32::try_from(most).unwrap_or(i32::MAX));
        if went > 0 && self.hold(host, Some(&(liquid, held + went))) { went as u32 } else { 0 }
    }
    fn extract(&self, host: &mut dyn ServerHost, _: &Transaction, _: usize, wanted: &FluidResource, most: u32) -> u32 {
        let Some((liquid, held)) = self.held(host) else { return 0 };
        let came = held.min(i32::try_from(most).unwrap_or(i32::MAX));
        if came == 0 || resource(host, &liquid).as_ref() != Some(wanted) {
            return 0;
        }
        let rest = (held > came).then(|| (liquid, held - came));
        if self.hold(host, rest.as_ref()) { came as u32 } else { 0 }
    }
}
