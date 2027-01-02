//! The original's blocks, told to the game: all 255 come out of `table.rs`.
use std::collections::BTreeMap;

use mod_api::{Block as Declared, BlockProperties, BlockShapes, BlockStateProperty, Compound, NoteInstrument, PushReaction, RandomTicks, ShapeEntityKind, StateLight, Tag};

use crate::bent;
use crate::tables::{Block, Push, State, Tables};

/// Every state's value of `fact`, for only the properties it depends on.
fn by_state<T: PartialEq>(block: &Block, fact: impl Fn(State) -> T) -> (Vec<String>, BTreeMap<String, T>) {
    let depends: Vec<usize> = (0..block.properties.len())
        .filter(|&at| {
            (0..block.states).any(|state| {
                let value = block.value(state, at);
                value > 0 && fact(state) != fact(block.with_value(state, at, 0))
            })
        })
        .collect();
    let values = (0..block.states)
        .filter(|&state| (0..block.properties.len()).all(|at| depends.contains(&at) || block.value(state, at) == 0))
        .map(|state| {
            let key: Vec<_> =
                depends.iter().map(|&at| block.properties[at].values[usize::from(block.value(state, at))]).collect();
            (key.join(","), fact(state))
        })
        .collect();
    (depends.iter().map(|&at| block.properties[at].name.to_owned()).collect(), values)
}

/// The shapes `which` names, for every state.
fn shapes(tables: &Tables, block: &Block, which: impl Fn(State) -> u16) -> BlockShapes {
    shaped(block, which, |shape| tables.shapes[usize::from(shape)].iter().map(|b| b.map(f64::from)).collect())
}

fn shaped<T: PartialEq>(block: &Block, which: impl Fn(State) -> T, boxes: impl Fn(T) -> Vec<[f64; 6]>) -> BlockShapes {
    let (properties, values) = by_state(block, which);
    if properties.is_empty() {
        return BlockShapes { properties, default: values.into_values().next().map(&boxes), values: BTreeMap::new() };
    }
    // A rail slope has only some of a rail's shapes, and a slope of ours never gets the others.
    let default = (block.given.contains(&"shape") && block.kind.contains("rail")).then(Vec::new);
    BlockShapes { properties, values: values.into_iter().map(|(key, shape)| (key, boxes(shape))).collect(), default }
}

/// What holds up what stands on it or hangs from it.
pub fn support(block: &Block, state: State) -> Vec<[f64; 6]> {
    if bent::is_bent(block) {
        return vec![bent::by_state(block, state)];
    }
    crate::tables::tables().shapes[usize::from(block.support(state))].iter().map(|one| one.map(f64::from)).collect()
}

/// A block as the game takes it.
///
/// Java asks a block for its outline, and apart from that for what it hides of its neighbours. Horizon takes the second from the
/// first. So the ordinary shape here is what a block hides, and everybody who looks at it is told its outline.
pub fn declare(tables: &Tables, block: &Block) -> Declared {
    let mut declared = Declared::new(block.id, block.template);
    let push = match block.push(block.default_state()) {
        Push::Normal => PushReaction::PushPull,
        Push::Destroy => PushReaction::Popped,
        Push::Block => PushReaction::Immoveable,
        Push::Ignore => PushReaction::IgnoreEntity,
        Push::PushOnly => PushReaction::Push,
    };
    declared.properties = BlockProperties {
        hardness: Some(block.hardness),
        explosion_resistance: Some(block.resistance),
        requires_tool: Some(block.needs_tool()),
        friction: Some(block.friction),
        map_color: Some(block.map_color),
        sounds: Some(block.sounds.to_owned()),
        push_reaction: Some(push),
        occludes: Some(block.can_occlude()),
        instrument: Some(match block.instrument {
            0 => NoteInstrument::Harp,
            1 => NoteInstrument::Basedrum,
            _ => NoteInstrument::Bass,
        }),
        // The copper rod turns green by and by, a framed one doesn't.
        random_ticks: block.id.ends_with("lightning_rod").then_some(RandomTicks::All(false)),
        ignited_by_lava: Some(block.lights_from_lava()),
        dynamic_light: Some(true),
        ..BlockProperties::default()
    };
    let (properties, values) = by_state(block, |state| block.light(state));
    if properties.is_empty() {
        declared.properties.light = values.into_values().next();
    } else {
        declared.state_light = Some(StateLight { properties, values, default: Some(0) });
    }
    declared.shapes = Some(shapes(tables, block, |state| block.occlusion(state)));
    declared.collision_shapes = Some(shapes(tables, block, |state| block.collision(state)));
    if bent::is_bent(block) {
        declared.collision_shapes = Some(shaped(block, |state| bent::by_state(block, state), |one| vec![one]));
    }
    declared.shapes_from_block_entity = bent::is_bent(block) || block.can_be_intangible();
    let outline = shapes(tables, block, |state| block.shape(state));
    declared.outline_context_shapes =
        [ShapeEntityKind::Item, ShapeEntityKind::Player, ShapeEntityKind::Living, ShapeEntityKind::Other]
            .map(|kind| (kind, outline.clone()))
            .into();
    if (0..block.states).any(|state| !tables.shapes[usize::from(block.interaction(state))].is_empty()) {
        declared.interaction_shapes = Some(shapes(tables, block, |state| block.interaction(state)));
    }
    for property in block.properties.iter().filter(|p| !block.given.contains(&p.name)) {
        let kind = if property.values == ["true", "false"] {
            BlockStateProperty::Boolean
        } else {
            BlockStateProperty::Enum { values: property.values.iter().map(|v| (*v).to_owned()).collect() }
        };
        declared.state_properties.insert(property.name.to_owned(), kind);
    }
    declared.default_state = block
        .properties
        .iter()
        .map(|p| (p.name.to_owned(), p.values[usize::from(p.default)].to_owned()))
        .collect();
    declared.redstone_conductor = Some(block.conducts());
    declared.item = block.own_item();
    // A block of planks burns in a furnace, and its item is made from one. Of the framed items only the two signs burn: they are
    // in the game's list of signs, and nothing else of ours is in a list of fuels.
    if declared.item && !block.id.contains("sign") {
        declared.components.push(("minecraft:cooking_fuel".to_owned(), None));
    }
    // Of the game's own these three have an empty list of things on their item, and the tank of the original has an empty tank.
    if matches!(block.id, "framedblocks:framed_hopper" | "framedblocks:framed_shelf" | "framedblocks:framed_chiseled_bookshelf") {
        declared.components.push(("minecraft:container".to_owned(), None));
    }
    if block.id == "framedblocks:framed_tank" {
        declared.components.push((crate::tank::CONTENTS.to_owned(), Some(Tag::Compound(Compound::new()))));
    }
    declared.wall_block = tables.blocks.iter().find(|wall| wall.item == block.id && wall.id != block.id).map(|wall| wall.id.to_owned());
    declared
}
