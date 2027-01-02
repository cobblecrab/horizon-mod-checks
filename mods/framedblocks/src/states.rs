//! Between Horizon's states and the original's: the same properties, in another order.
use crate::tables::{State, tables};
use std::collections::HashMap;
use std::sync::OnceLock;

use mod_api::{BlockKey, BlockMetadata, BlockState, Compound, FluidKey, FluidState, Registrar, StateConstraint, Tag};

struct Known {
    keys: Vec<BlockKey>,
    numbers: HashMap<BlockKey, u16>,
    /// For each block, the original's state for each of Horizon's.
    orders: Vec<OnceLock<Vec<State>>>,
    water: Option<FluidKey>,
}

static KNOWN: OnceLock<Known> = OnceLock::new();

/// Asks for the keys of all blocks, once.
pub fn know(registrar: &mut dyn Registrar) {
    let keys: Vec<_> = tables().blocks.iter().map(|block| registrar.block_key(block.id)).collect();
    let numbers = keys.iter().enumerate().map(|(at, key)| (*key, at as u16)).collect();
    let orders = keys.iter().map(|_| OnceLock::new()).collect();
    let water = Some(registrar.fluid_key("minecraft:water"));
    let _ = KNOWN.set(Known { keys, numbers, orders, water });
}

/// Still water, as `Fluids.WATER`.
pub fn is_water(fluid: &FluidState) -> bool {
    fluid.is_source() && KNOWN.get().is_some_and(|known| known.water == Some(fluid.fluid))
}

/// The number of one of the mod's blocks.
pub fn number(key: BlockKey) -> Option<u16> {
    KNOWN.get()?.numbers.get(&key).copied()
}

pub fn key(block: u16) -> Option<BlockKey> {
    KNOWN.get()?.keys.get(usize::from(block)).copied()
}

/// Which of the mod's blocks this is and the original's number of its state; `None` for any other block.
pub fn of(metadata: &dyn BlockMetadata, state: BlockState) -> Option<(u16, State)> {
    let known = KNOWN.get()?;
    let number = known.numbers.get(&state.block()).copied()?;
    let order = known.orders[usize::from(number)].get_or_init(|| {
        // What the block it is made like has and the original doesn't, such as water in double stairs, changes nothing here.
        let block = &tables().blocks[usize::from(number)];
        let mut more = Vec::new();
        let _ = state.visit_properties(metadata, |name, _| {
            if block.property(name).is_none() {
                more.push(name.to_owned());
            }
        });
        let mut order = Vec::new();
        for own in 0..block.states {
            let mut all: Vec<_> = made(metadata, number, own).into_iter().collect();
            for name in &more {
                let other = |state: BlockState| ["true", "false"].into_iter().filter_map(move |value| state.with(metadata, name, value).ok());
                all = all.into_iter().flat_map(other).collect();
            }
            for there in all {
                let at = usize::from(there.ordinal());
                if order.len() <= at {
                    order.resize(at + 1, 0);
                }
                order[at] = own;
            }
        }
        order
    });
    Some((number, *order.get(usize::from(state.ordinal()))?))
}

/// The same as [`of`], for where nobody can say what a state is: only once `of` was asked about the block.
pub fn known(state: BlockState) -> Option<(u16, State)> {
    let known = KNOWN.get()?;
    let number = known.numbers.get(&state.block()).copied()?;
    Some((number, *known.orders[usize::from(number)].get()?.get(usize::from(state.ordinal()))?))
}

/// Horizon's state for a state of the original.
pub fn made(metadata: &dyn BlockMetadata, block: u16, state: State) -> Option<BlockState> {
    let of = &tables().blocks[usize::from(block)];
    let properties: Vec<_> = (0..of.properties.len())
        .map(|at| {
            let property = &of.properties[at];
            StateConstraint::new(property.name, property.values[usize::from(of.value(state, at))])
        })
        .collect();
    BlockState::of(metadata, key(block)?, &properties).ok()
}

fn text(tag: Option<&Tag>) -> Option<String> {
    match tag? {
        Tag::String(text) => Some(text.to_string_lossy()),
        _ => None,
    }
}

/// The name in a saved state. A block that is as it usually is can be saved as just that. Else Minecraft 26.4 calls it `id`, 26.1 `Name`.
pub fn name(tag: &Tag) -> Option<String> {
    text(Some(tag)).or_else(|| text(tag.get("id").or_else(|| tag.get("Name"))))
}

/// The block a saved state names, and its state: `properties`, or `Properties` in 26.1.
pub fn read(metadata: &dyn BlockMetadata, block: impl Fn(&str) -> Option<BlockKey>, tag: &Tag) -> Option<BlockState> {
    let id = name(tag)?;
    let block = block(&id)?;
    let mut state = BlockState::of(metadata, block, &[]).ok()?;
    if let Some(Tag::Compound(properties)) = tag.get("properties").or_else(|| tag.get("Properties")) {
        for (name, value) in properties {
            if let Some(value) = text(Some(value)) {
                // What the block doesn't have stays as it usually is, as in the game's own reading.
                state = state.with(metadata, &name.to_string_lossy(), &value).unwrap_or(state);
            }
        }
    }
    Some(state)
}

pub fn write(metadata: &dyn BlockMetadata, state: BlockState) -> Option<Tag> {
    let mut properties = Compound::new();
    state
        .visit_properties(metadata, |name, value| {
            properties.insert(name.into(), Tag::String(value.into()));
        })
        .ok()?;
    let mut tag = Compound::new();
    tag.insert("id".into(), Tag::String(metadata.name(state.block()).ok()?.into()));
    if !properties.is_empty() {
        tag.insert("properties".into(), Tag::Compound(properties));
    }
    Some(Tag::Compound(tag))
}
