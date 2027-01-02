//! What some blocks do by themselves: gates that open, tubes and ladders to climb in, and where mobs can go.
//! `FramedGateBlock`, `FramedLadderBlock`, `FramedTubeBlock`, `FramedCornerTubeBlock` and `isPathfindable` of the original.
use mod_api::{
    BlockClick, BlockPart, BlockState, BlockUpdateFlags, ClientHost, ConnectsToEvent, GameEventContext, Hand, Host, HostBlockStates, RandomSource, InteractionResult, IsLadderEvent,
    IsPathfindableEvent, LevelDimension, LevelHost, LevelRef, LevelWriteHost, LoopContext, MakesOpenTrapdoorAboveClimbableEvent, NeighborChangedV2Event, PathComputationType,
    Registrar, ServerHost, SoundPlay, SoundSource, UseWithoutItemEvent,
};

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::RwLock;

use crate::cut::Dir;
use crate::entity::tagged;
use crate::states;
use crate::tables::{Block, State, tables};

struct Gate {
    by_hand: bool,
    opens: &'static str,
    closes: &'static str,
}

const WOOD: Gate = Gate { by_hand: true, opens: "minecraft:block.wooden_door.open", closes: "minecraft:block.wooden_door.close" };
const IRON: Gate = Gate { by_hand: false, opens: "minecraft:block.iron_door.open", closes: "minecraft:block.iron_door.close" };

struct Joined;

struct Climbed;

struct Passed;

pub fn register(registrar: &mut dyn Registrar) {
    for block in &tables().blocks {
        let key = registrar.block_key(block.id);
        registrar.block_part(key, Passed);
        match block.id {
            "framedblocks:framed_gate" => registrar.block_part(key, WOOD),
            "framedblocks:framed_iron_gate" => registrar.block_part(key, IRON),
            "framedblocks:framed_ladder" | "framedblocks:framed_tube" | "framedblocks:framed_corner_tube" => registrar.block_part(key, Climbed),
            "framedblocks:framed_fence" | "framedblocks:framed_wall" => registrar.block_part(key, Joined),
            _ => {}
        }
    }
}

fn block_of(state: Option<(u16, State)>) -> Option<(&'static Block, State)> {
    state.map(|(number, own)| (&tables().blocks[usize::from(number)], own))
}

fn middle(pos: [i32; 3]) -> [f64; 3] {
    pos.map(|at| f64::from(at) + 0.5)
}

/// `level.getRandom().nextFloat() * .1F + .9F`
fn pitch(random: f32) -> f32 {
    random * 0.1 + 0.9
}

thread_local! {
    /// Gates that redstone moved in this tick, for sculk to hear: where the redstone comes in, the game can't be told that. Each region
    /// has a thread of its own and tells what happened in it.
    static HEARD: RefCell<Vec<(LevelDimension, [i32; 3], bool)>> = const { RefCell::new(Vec::new()) };
}

pub fn on_level(host: &mut dyn ServerHost, level: LevelRef) {
    if HEARD.with_borrow(Vec::is_empty) {
        return;
    }
    let here = level.dimension().id(host);
    let (now, later): (Vec<_>, Vec<_>) = HEARD.take().into_iter().partition(|(dimension, ..)| Some(dimension.key().id()) == here.as_deref());
    HEARD.set(later);
    for (_, pos, open) in now {
        let told = GameEventContext { source_entity: None, affected_state: None };
        level.game_event(host, if open { "minecraft:block_open" } else { "minecraft:block_close" }, middle(pos), told);
    }
}

#[mod_api::horizon_part]
impl BlockPart for Gate {
    fn neighbor_changed_v2(&self, level: &mut dyn LevelWriteHost, event: &mut NeighborChangedV2Event) {
        // One gate that opens doesn't take the next one with it.
        if event.changed == event.state.block() {
            return;
        }
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let word = |on: bool| if on { "true" } else { "false" };
        let powered = level.has_neighbor_signal(pos);
        if level.state_property(event.state, "powered") == Some(word(powered)) {
            return;
        }
        if level.state_property(event.state, "open") != Some(word(powered)) {
            let random = level.random().map_or(0.5, |mut random| {
                let next = random.next_float();
                level.set_random(random);
                next
            });
            level.play_sound(if powered { self.opens } else { self.closes }, middle(pos), SoundSource::Blocks as usize, 1.0, pitch(random));
            HEARD.with_borrow_mut(|heard| heard.push((event.dimension, pos, powered)));
        }
        let blocks = level.block_states();
        if let Ok(new) = event.state.with(&blocks, "powered", word(powered)).and_then(|state| state.with(&blocks, "open", word(powered))) {
            level.set_block(pos, new, BlockUpdateFlags::CLIENTS);
        }
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, event: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        if !self.by_hand {
            return None;
        }
        let player = host.player(event.click.player)?;
        let level = player.entity().level(host)?;
        let pos = event.click.pos;
        let open = event.state.property(&host.block_states(), "open").ok()?? != "true";
        let new = event.state.with(&host.block_states(), "open", if open { "true" } else { "false" }).ok()?;
        level.set_block(host, pos, new, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS).ok()?;
        let random = random(host, level);
        let sound = if open { self.opens } else { self.closes };
        // The player's own game made the sound already.
        level.play_sound_except(host, sound, middle(pos), SoundSource::Blocks, 1.0, pitch(random), Some(player));
        let told = GameEventContext { source_entity: Some(player.entity()), affected_state: None };
        level.game_event(host, if open { "minecraft:block_open" } else { "minecraft:block_close" }, middle(pos), told);
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockPart for Joined {
    /// One that is locked without an arm on this side gets none from here either.
    fn connects_to(&self, level: &dyn LevelHost, event: &mut ConnectsToEvent) {
        if event.neighbour.block() != event.state.block() {
            return;
        }
        let Some((block, own)) = block_of(states::of(&level.block_states(), event.neighbour)) else { return };
        let side = Dir::ALL[event.direction as usize].opposite().name();
        if block.is(own, "locked") && matches!(block.get(own, side), Some("false" | "none")) {
            event.connected = false;
        }
    }
}

/// The level's next random number, from 0 to 1.
pub fn random(host: &mut dyn ServerHost, level: LevelRef) -> f32 {
    level.random(host).map_or(0.5, |mut random| {
        let next = random.next_float();
        level.set_random(host, random);
        next
    })
}

/// What a click with nothing that fits in a frame does in the clicking player's own game.
pub fn predict(host: &mut dyn ClientHost, click: &BlockClick<'_>) -> Option<InteractionResult> {
    let level = host.player(click.player)?.entity().level(host)?;
    let state = level.block_state(host, click.pos)?;
    let (block, own) = block_of(states::of(&host.block_states(), state))?;
    if block.id != "framedblocks:framed_gate" || click.hand != Hand::Main {
        return None;
    }
    let sound = if block.is(own, "open") { WOOD.closes } else { WOOD.opens };
    let random = level.random(host).map_or(0.5, |mut random| random.next_float());
    let _ = host.play_local_sound(&SoundPlay::at(sound, SoundSource::Blocks, middle(click.pos)).with_pitch(pitch(random)), 0);
    Some(InteractionResult::Success)
}

/// Which way every trapdoor looks: where a player climbs, the game can't say it.
static TRAPDOORS: RwLock<Option<HashMap<BlockState, Dir>>> = RwLock::new(None);

/// The tags are read, again perhaps.
pub fn know_trapdoors(host: &dyn Host) {
    let blocks = host.block_states();
    let states = tagged(host, "minecraft:trapdoors").into_iter().filter_map(|block| blocks.states_of(block)).flat_map(|states| states.iter());
    let looks = states.filter_map(|state| {
        let to = state.property(&blocks, "facing").ok()??;
        Some((state, Dir::ALL.into_iter().find(|dir| dir.name() == to)?))
    });
    *TRAPDOORS.write().unwrap_or_else(|e| e.into_inner()) = Some(looks.collect());
}

fn climbs(state: BlockState) -> Option<bool> {
    let (block, own) = block_of(states::known(state))?;
    Some(match block.id {
        "framedblocks:framed_tube" => block.get(own, "axis") == Some("y"),
        "framedblocks:framed_corner_tube" => block.get(own, "orientation").is_some_and(|to| to.starts_with("up_") || to.starts_with("down_")),
        _ => true,
    })
}

#[mod_api::horizon_part]
impl BlockPart for Climbed {
    fn is_ladder(&self, _: &dyn LoopContext, event: &mut IsLadderEvent) {
        event.ladder = climbs(event.state).unwrap_or(event.ladder);
    }

    /// Climbing on through an open trapdoor right above.
    fn makes_open_trapdoor_above_climbable(&self, _: &dyn LoopContext, event: &mut MakesOpenTrapdoorAboveClimbableEvent) {
        let Some((block, own)) = block_of(states::known(event.state)) else { return };
        if block.id == "framedblocks:framed_ladder" {
            let trapdoors = TRAPDOORS.read().unwrap_or_else(|e| e.into_inner());
            let looks = trapdoors.as_ref().and_then(|all| all.get(&event.trapdoor));
            event.climbable = looks.is_some_and(|to| block.get(own, "facing") == Some(to.opposite().name()));
        }
    }
}

#[mod_api::horizon_part]
impl BlockPart for Passed {
    fn is_pathfindable(&self, host: &dyn Host, event: &mut IsPathfindableEvent) {
        if let Some((block, own)) = block_of(states::of(&host.block_states(), event.state)) {
            event.pathfindable = block.passable(own)[match event.kind {
                PathComputationType::Land => 0,
                PathComputationType::Water => 1,
                PathComputationType::Air => 2,
            }];
        }
    }
}
