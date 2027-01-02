//! Flames, smoke and red dust. In Java the framed torches and the lever are the game's own kinds of block, so they do what those do in
//! `animateTick`: `TorchBlock`, `WallTorchBlock`, `RedstoneTorchBlock`, `RedstoneWallTorchBlock` and `LeverBlock`. Horizon only does it
//! for blocks with Minecraft's own names.
use crate::cut::Dir;
use crate::states;
use crate::tables::{Block, State, tables};
use std::sync::OnceLock;

use mod_api::{BlockAnimateTickEvent, ClientHost, HostBlockStates, ParticleKey, ParticleOptions, RandomSource, Registrar};

struct Kinds {
    smoke: ParticleKey,
    /// Of a plain torch, a soul torch and a copper torch.
    flames: [ParticleKey; 3],
    dust: ParticleKey,
}

static KINDS: OnceLock<Kinds> = OnceLock::new();

pub fn know(registrar: &mut dyn Registrar) {
    let mut key = |id: &str| registrar.particle_key(&format!("minecraft:{id}"));
    let _ = KINDS.set(Kinds {
        smoke: key("smoke"),
        flames: ["flame", "soul_fire_flame", "copper_fire_flame"].map(&mut key),
        dust: key("dust"),
    });
}

fn facing(block: &Block, state: State) -> [f64; 3] {
    let facing = Dir::ALL.into_iter().find(|dir| Some(dir.name()) == block.get(state, "facing"));
    facing.unwrap_or(Dir::Up).normal().map(f64::from)
}

/// Asked for more than a thousand blocks around the player, twenty times a second.
pub fn tick(host: &mut dyn ClientHost, event: &mut BlockAnimateTickEvent<'_>) {
    let Some(number) = states::number(event.state.block()) else { return };
    let block = &tables().blocks[usize::from(number)];
    let Some(name) = block.id.strip_prefix("framedblocks:framed_") else { return };
    let (torch, lever) = (name.ends_with("torch"), name == "lever");
    if !torch && !lever {
        return;
    }
    let Some((_, state)) = states::of(&host.block_states(), event.state) else { return };
    let Some(kinds) = KINDS.get() else { return };
    let pos = event.pos.map(f64::from);
    let red = |scale: f32| ParticleOptions { color: [1.0, 0.0, 0.0, 1.0], scale, ..ParticleOptions::simple(kinds.dust) };
    if lever {
        if block.is(state, "powered") && event.random.next_float() < 0.25 {
            let facing = facing(block, state);
            let front = match block.get(state, "face") {
                Some("ceiling") => [0.0, -1.0, 0.0],
                Some("floor") => [0.0, 1.0, 0.0],
                _ => facing,
            };
            host.add_particle(&red(0.5), std::array::from_fn(|i| pos[i] + 0.5 - 0.1 * facing[i] - 0.2 * front[i]), [0.0; 3]);
        }
        return;
    }
    let mut at = [pos[0] + 0.5, pos[1] + 0.7, pos[2] + 0.5];
    if name.contains("wall") {
        let facing = facing(block, state);
        at = [at[0] - 0.27 * facing[0], at[1] + 0.22, at[2] - 0.27 * facing[2]];
    }
    if name.starts_with("redstone") {
        if block.is(state, "lit") {
            let at = at.map(|v| v + (event.random.next_double() - 0.5) * 0.2);
            host.add_particle(&red(1.0), at, [0.0; 3]);
        }
        return;
    }
    let flame = if name.starts_with("soul") { 1 } else { usize::from(name.starts_with("copper")) * 2 };
    for kind in [kinds.smoke, kinds.flames[flame]] {
        host.add_particle(&ParticleOptions::simple(kind), at, [0.0; 3]);
    }
}
