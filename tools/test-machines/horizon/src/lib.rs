//! Batteries, and a block that pushes and pulls power. The other half is ../neoforge/testmachines/TestMachines.java.
use mod_api::{
    BlockEntityEvent, BlockEntityPart, BlockEntityTickEvent, BlockEntityTicksEvent, ComponentId,
    ComponentTypesEvent, Compound, Direction, ENERGY, FLUIDS, FluidIdentity, FluidResource,
    FluidStack, Hooks, Host, HostTransaction, ITEM_ENERGY, ItemComponentEnergy, LevelSide,
    ModFluidTanks, Registrar, RegistrationContext, ServerHost, Tag,
};

const POWER: &str = "testmachines:energy";
/// The side of the neighbour that is touched, and where that neighbour is.
const SIDES: [(Direction, [i32; 3]); 6] = [
    (Direction::Up, [0, -1, 0]),
    (Direction::Down, [0, 1, 0]),
    (Direction::South, [0, 0, -1]),
    (Direction::North, [0, 0, 1]),
    (Direction::East, [-1, 0, 0]),
    (Direction::West, [1, 0, 0]),
];

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn component_types(&self, _: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.push(POWER.to_owned());
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        for (item, most, at_once) in [
            ("battery", 10_000, 10_000),
            ("slow_battery", 1_000, 30),
            ("deep_battery", 2_000_000_000, 2_000_000_000),
            ("small_battery", 1_000, 1_000),
            ("coal_battery", 10_000, 10_000),
        ] {
            registrar.item_capability(
                &ITEM_ENERGY,
                &format!("testmachines:{item}"),
                move |_, place| {
                    let power = ComponentId::new(POWER)?;
                    Some(Box::new(ItemComponentEnergy::new(
                        place.clone(),
                        power,
                        most,
                        at_once,
                        most,
                    )))
                },
            );
        }
        let kind = registrar
            .block_entity_type("power_tester")
            .blocks(&["power_tester"])
            .build();
        registrar
            .block_entity_part(&kind, Machine)
            .expect("the only part of this block");
        let kind = registrar
            .block_entity_type("liquid_tester")
            .blocks(&["liquid_tester"])
            .build();
        registrar
            .block_entity_part(&kind, LiquidMachine)
            .expect("the only part of this block");
        registrar
            .block_entity_type("liquid_tank")
            .blocks(&["liquid_tank"])
            .build();
        let mut tank = ModFluidTanks::default();
        tank.tanks = vec![5000];
        tank.faces = std::array::from_fn(|_| vec![0]);
        tank.inputs = vec![0];
        tank.outputs = vec![0];
        let block = registrar.block_key("testmachines:liquid_tank");
        registrar.block_fluids(&block, tank);
    }
}

fn number(saved: &Compound, key: &str, start: i32) -> i32 {
    match saved.get(&key.into()) {
        Some(Tag::Int(number)) => *number,
        _ => start,
    }
}

/// What both kinds of testers start with.
fn start() -> Compound {
    [
        ("push", 0),
        ("pushed", 0),
        ("pull", 0),
        ("pulled", 0),
        ("amount", -1),
        ("capacity", -1),
    ]
    .into_iter()
    .map(|(key, number)| (key.into(), Tag::Int(number)))
    .collect()
}

struct Machine;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Machine {}

#[mod_api::horizon_part]
impl BlockEntityPart for Machine {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity(&self, _: LevelSide<'_>, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        Some(start())
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        let saved = &mut event.entity.nbt;
        let (push, pull) = (number(saved, "push", 0), number(saved, "pull", 0));
        let (mut pushed, mut pulled) = (number(saved, "pushed", 0), number(saved, "pulled", 0));
        for (opposite, step) in SIDES {
            let there = std::array::from_fn(|i| pos[i] + step[i]);
            let Some(power) = level.capability(host, &ENERGY, there, Some(opposite)) else {
                continue;
            };
            let moved = host.transaction(|host, tx| {
                let gave = if push > 0 {
                    power.insert(host, tx, push as u32)
                } else {
                    0
                };
                let took = if pull > 0 {
                    power.extract(host, tx, pull as u32)
                } else {
                    0
                };
                Ok::<_, ()>((gave, took))
            });
            if let Ok((gave, took)) = moved {
                pushed = pushed.wrapping_add(gave as i32);
                pulled = pulled.wrapping_add(took as i32);
            }
        }
        let below = level.capability(host, &ENERGY, [pos[0], pos[1] - 1, pos[2]], None);
        let (amount, capacity) = below.map_or((-1, -1), |power| {
            (power.amount(host) as i32, power.capacity(host) as i32)
        });
        for (key, now) in [
            ("push", push),
            ("pushed", pushed),
            ("pull", pull),
            ("pulled", pulled),
            ("amount", amount),
            ("capacity", capacity),
        ] {
            saved.insert(key.into(), Tag::Int(now));
        }
    }
}

struct LiquidMachine;

#[mod_api::horizon_part]
impl mod_api::BlockPart for LiquidMachine {}

#[mod_api::horizon_part]
impl BlockEntityPart for LiquidMachine {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity(&self, _: LevelSide<'_>, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        Some(start())
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        let Some(water) = host.fluid_key("minecraft:water") else {
            return;
        };
        let water = FluidResource::of(&FluidStack {
            fluid: FluidIdentity::Resolved(water),
            amount: 1,
            components: None,
        });
        let saved = &mut event.entity.nbt;
        let (push, pull) = (number(saved, "push", 0), number(saved, "pull", 0));
        let (mut pushed, mut pulled) = (number(saved, "pushed", 0), number(saved, "pulled", 0));
        for (opposite, step) in SIDES {
            let there = std::array::from_fn(|i| pos[i] + step[i]);
            let Some(tank) = level.capability(host, &FLUIDS, there, Some(opposite)) else {
                continue;
            };
            let moved = host.transaction(|host, tx| {
                let gave = if push > 0 {
                    tank.insert(host, tx, 0, &water, push as u32)
                } else {
                    0
                };
                let took = match tank.resource(host, 0) {
                    Some(held) if pull > 0 => tank.extract(host, tx, 0, &held, pull as u32),
                    _ => 0,
                };
                Ok::<_, ()>((gave, took))
            });
            if let Ok((gave, took)) = moved {
                pushed = pushed.wrapping_add(gave as i32);
                pulled = pulled.wrapping_add(took as i32);
            }
        }
        let below = level.capability(host, &FLUIDS, [pos[0], pos[1] - 1, pos[2]], None);
        let (amount, capacity) = below.map_or((-1, -1), |tank| {
            (
                tank.amount(host, 0) as i32,
                tank.capacity(host, 0, &water) as i32,
            )
        });
        for (key, now) in [
            ("push", push),
            ("pushed", pushed),
            ("pull", pull),
            ("pulled", pulled),
            ("amount", amount),
            ("capacity", capacity),
        ] {
            saved.insert(key.into(), Tag::Int(now));
        }
    }
}
