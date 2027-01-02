//! `DoubleGate`: gates that swing open like doors. Those of the same kind that touch each other and look the same way go along,
//! however many there are.
use crate::facing;
use mod_api::{
    BlockKey, BlockPart, BlockState, BlockUpdateFlags, HostBlockStates, InteractionResult, ItemKey, LevelHost, LevelRef, LevelTicksHost, MirrorEvent,
    RandomSource, RotateEvent, ServerHost, SetPlacedByEvent, SoundSource, StateForPlacementEvent, StructureMirror,
    UpdateShapeEvent, UseItemOnEvent, WorldgenHost,
};

type Pos = [i32; 3];

pub struct Gate {
    pub block: BlockKey,
    pub item: ItemKey,
}

/// `getHinge`: on the side of the click, seen by who places it.
fn hinge(looks: &str, pos: Pos, hit: [f64; 3]) -> &'static str {
    let (x, z) = (hit[0] - f64::from(pos[0]), hit[2] - f64::from(pos[2]));
    let right = match looks {
        "west" => z < 0.5,
        "east" => z > 0.5,
        "north" => x > 0.5,
        _ => x < 0.5,
    };
    if right { "right" } else { "left" }
}

/// `fenceGate`: opens or closes this one and then every one around it, corners too. `turn` does it for one place and says whether
/// something was there to turn. The original calls itself for each next one; this goes the same way round, but can't run out of room.
fn flood(start: Pos, mut turn: impl FnMut(Pos) -> bool) {
    if !turn(start) {
        return;
    }
    let mut open = vec![(start, 0)];
    while let Some((pos, next)) = open.last_mut() {
        if *next == 27 {
            open.pop();
            continue;
        }
        let there = [pos[0] + *next / 9 - 1, pos[1] + *next / 3 % 3 - 1, pos[2] + *next % 3 - 1];
        *next += 1;
        if turn(there) {
            open.push((there, 0));
        }
    }
}

impl Gate {
    fn part(&self, level: &dyn LevelHost, pos: Pos) -> &'static str {
        let above = level.block_state([pos[0], pos[1] + 1, pos[2]]);
        if above.is_some_and(|state| state.block() == self.block) { "bottom" } else { "top" }
    }

    fn turn_all(&self, host: &mut dyn ServerHost, level: LevelRef, clicked: Pos, facing: &str, open: &str) {
        flood(clicked, |pos| {
            let Some(state) = level.block_state(&*host, pos).filter(|state| state.block() == self.block) else { return false };
            let states = host.block_states();
            let says = |name| state.property(&states, name).ok().flatten();
            if says("open") == Some(open) || says("facing") != Some(facing) {
                return false;
            }
            let Ok(turned) = state.with(&states, "open", open) else { return false };
            level.set_block(host, pos, turned, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS).is_ok()
        });
    }
}

#[mod_api::horizon_part]
impl BlockPart for Gate {
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let pos = [event.context.pos.x, event.context.pos.y, event.context.pos.z];
        let looks = facing::looks(event.context.placer());
        let state = level.state_with_property(event.state, "facing", looks)?;
        let state = level.state_with_property(state, "hinge", hinge(looks, pos, event.context.hit))?;
        level.state_with_property(state, "fencepart", self.part(level, pos)).map(Some)
    }

    fn update_shape(&self, level: &mut dyn LevelTicksHost, event: &mut UpdateShapeEvent) -> Option<BlockState> {
        let part = self.part(&*level, [event.pos.x, event.pos.y, event.pos.z]);
        level.state_with_property(event.state, "fencepart", part)
    }

    /// One that is put on top of another gets its hinge on the same side.
    fn set_placed_by(&self, host: &mut dyn ServerHost, event: &mut SetPlacedByEvent<'_>) {
        let below = event.level.block_state(&*host, [event.pos[0], event.pos[1] - 1, event.pos[2]]);
        let here = event.level.block_state(&*host, event.pos);
        let (Some(below), Some(here)) = (below, here) else { return };
        if below.block() != self.block || here.block() != self.block {
            return;
        }
        let states = host.block_states();
        let Some(side) = below.property(&states, "hinge").ok().flatten() else { return };
        if let Ok(state) = event.state.with(&states, "hinge", side) {
            let _ = event.level.set_block(host, event.pos, state, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        }
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let level = host.player(click.player)?.entity().level(host)?;
        let middle = click.pos.map(|at| f64::from(at) + 0.5);
        if click.stack.is_some_and(|stack| stack.item() == self.item) {
            let pitch = level.with_random(host, |random| random.next_float())? * 0.1 + 0.8;
            level.play_sound(host, "minecraft:block.wood.place", middle, SoundSource::Blocks, 0.5, pitch);
            return Some(InteractionResult::Pass);
        }
        let states = host.block_states();
        let says = |name| event.state.property(&states, name).ok().flatten();
        let (facing, open) = (says("facing")?.to_owned(), if says("open") == Some("true") { "false" } else { "true" });
        self.turn_all(host, level, click.pos, &facing, open);
        let sound = if open == "true" { "minecraft:block.wooden_door.open" } else { "minecraft:block.wooden_door.close" };
        level.play_sound(host, sound, middle, SoundSource::Blocks, 1.0, 1.0);
        Some(InteractionResult::Success)
    }

    fn rotate(&self, context: &dyn WorldgenHost, event: &mut RotateEvent<'_>) {
        facing::rotate(context, event);
    }

    fn mirror(&self, context: &dyn WorldgenHost, event: &mut MirrorEvent<'_>) {
        let facing = context.state_property(event.state, "facing");
        let back = match (event.mirror, facing.as_deref()) {
            (StructureMirror::LeftRight, Some("north")) => Some("south"),
            (StructureMirror::LeftRight, Some("south")) => Some("north"),
            (StructureMirror::FrontBack, Some("west")) => Some("east"),
            (StructureMirror::FrontBack, Some("east")) => Some("west"),
            _ => None,
        };
        *event.mirrored = back.and_then(|side| context.state_with_property(event.state, "facing", side)).unwrap_or(event.state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_gate_that_touches_goes_along_and_no_other() {
        let mut shut: BTreeSet<Pos> = (0..20_000).map(|x| [x, x % 2, 0]).collect();
        shut.extend([[-1, 1, 1], [-3, 0, 0], [5, 3, 0]]);
        let mut order = Vec::new();
        flood([3, 1, 0], |pos| shut.remove(&pos) && { order.push(pos); true });
        assert_eq!(shut.into_iter().collect::<Vec<_>>(), [[-3, 0, 0], [5, 3, 0]]);
        assert_eq!(order[..5], [[3, 1, 0], [2, 0, 0], [1, 1, 0], [0, 0, 0], [-1, 1, 1]]);
        flood([9, 9, 9], |_| false);
    }

    #[test]
    fn the_hinge_is_on_the_side_of_the_click() {
        let at = |looks, x, z| hinge(looks, [10, 0, -5], [10.0 + x, 0.2, -5.0 + z]);
        for (looks, x, z, side) in [
            ("north", 0.6, 0.1, "right"), ("north", 0.4, 0.9, "left"), ("south", 0.4, 0.9, "right"), ("south", 0.6, 0.1, "left"),
            ("west", 0.9, 0.4, "right"), ("west", 0.1, 0.6, "left"), ("east", 0.1, 0.6, "right"), ("east", 0.9, 0.4, "left"), ("north", 0.5, 0.5, "left"),
        ] {
            assert_eq!(at(looks, x, z), side, "{looks} {x} {z}");
        }
    }
}
