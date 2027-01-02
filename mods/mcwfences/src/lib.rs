//! Macaw's Fences and Walls for Horizon.
//!
//! The blocks themselves are data, written by tools/macaw/generate.py: most do nothing that Minecraft's own fences and gates
//! don't. This is what data can't say: what the tall metal fences join and which part of a tall one a block is (`metal`), the
//! gates that open like doors (`gate`), the fences that hurt (`wired`), the grey line below some names, and what the shapes mean
//! for light, redstone, mobs and what hangs on them (`shapes`).
use mod_api::{
    BlockKey, BlockPart, ClientHost, FireOddsEvent, Flow, Hooks, HostSide, InteractionResult, ItemTooltipEvent, LevelHost, LevelTickPostEvent,
    LogicalSide, Registrar, RegistrationContext, TagsUpdatedEvent, UseItemOnBlockEvent, UsePhase,
};
use std::path::Path;
use std::sync::{Arc, OnceLock};

mod facing;
#[cfg(test)]
mod files;
mod gate;
mod metal;
pub mod names;
mod shapes;
mod told;
mod wired;
pub use wired::{HURTS, prick_later, pricked};

const ID: &str = "mcwfences";
/// The file that says the tables were corrected. Its number goes up when `right` changes.
const DONE: &str = "mcwfences-shapes-1.txt";

/// Fire burns none of them, wood and hedges too: the original never put them in the fire's list.
struct Unburnt;

#[mod_api::horizon_part]
impl BlockPart for Unburnt {
    fn fire_odds(&self, _: &dyn LevelHost, _: &mut FireOddsEvent) -> Option<(i32, i32)> {
        Some((0, 0))
    }
}

#[derive(Default)]
pub struct Fences {
    gates: Arc<OnceLock<Vec<BlockKey>>>,
    tagged: metal::Tagged,
}

#[mod_api::horizon_mod]
impl Hooks for Fences {
    /// Nothing changes here. Because the mod listens, Horizon lets the creative search look in what each item shows, as Java does.
    fn item_tooltip(&self, _: &dyn ClientHost, _: &mut ItemTooltipEvent<'_>) {}

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        told::register(registrar);
        let mut gates = Vec::new();
        for id in names::GATES {
            let (block, item) = (registrar.block_key(id), registrar.item_key(id));
            registrar.block_part(block, gate::Gate { block, item });
            gates.push(block);
        }
        let _ = self.gates.set(gates);
        for id in names::METAL {
            let block = registrar.block_key(id);
            registrar.block_part(block, metal::Metal { block, middle: names::MIDDLE.contains(&id), gates: self.gates.clone(), tagged: self.tagged.clone(), states: Default::default() });
        }
        for id in names::ALL {
            let block = registrar.block_key(id);
            registrar.block_part(block, Unburnt);
        }
        for id in names::WIRED {
            let block = registrar.block_key(id);
            registrar.block_part(block, wired::Wired);
        }
    }

    fn tags_updated(&self, _: HostSide, _: &mut TagsUpdatedEvent) {
        self.tagged.forget();
    }

    fn level_tick_post(&self, host: HostSide, _: &mut LevelTickPostEvent) {
        self.tagged.look_at_the_clock();
        if let HostSide::Server(host) = host {
            wired::hurt(host);
        }
    }

    /// The player's own game knows at once that a gate was used: the arm swings, and nothing in the hand is put down. The server
    /// does the rest, also when it's another of the same gate that is put down (`DoubleGate.useItemOn`).
    fn use_item_on_block(&self, host: HostSide, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        let click = event.click;
        let HostSide::Client(host) = host else { return Flow::Continue };
        if click.side != LogicalSide::Client || event.phase != UsePhase::Block {
            return Flow::Continue;
        }
        let level = host.player(click.player).and_then(|player| player.entity().level(host));
        let Some(state) = level.and_then(|level| level.block_state(host, click.pos)) else { return Flow::Continue };
        if !self.gates.get().is_some_and(|all| all.contains(&state.block())) {
            return Flow::Continue;
        }
        *event.cancellation_result = InteractionResult::Success;
        event.cancelled = true;
        Flow::Cancel
    }
}

/// `isFaceSturdy` of what stands 1.5 high: the middle of its top and bottom holds something, and so does each side it reaches.
fn sturdy(reaches: impl Fn(&str) -> bool) -> u32 {
    192 + [("north", 256), ("south", 512), ("west", 1024), ("east", 2048)].iter().filter(|(side, _)| reaches(side)).map(|(_, bit)| bit).sum::<u32>()
}

/// What the original answers for the blocks with a shape of their own. All others have the answers of what they are made like.
fn right(state: &shapes::State) -> Option<shapes::Row> {
    let block = state.block.as_str();
    let is = |ids: &[&str]| ids.contains(&block);
    let joined = || sturdy(|side| state.says(side) == "true");
    if is(&names::WIDE) {
        // Parrots and ocelots can be put on a hedge, as on leaves. Under water nothing else can.
        let (dry, leaves) = (state.says("waterlogged") != "true", block.ends_with("_hedge"));
        let flags = 512 + if dry { 128 } else { 0 } + if leaves { 16 } else { 0 };
        return Some(shapes::Row { sturdy: joined(), flags, path: "FENCE", height: 1.5 });
    }
    if is(&names::METAL) {
        return Some(shapes::Row { sturdy: joined(), flags: 640, path: "FENCE", height: 1.5 });
    }
    let open = state.says("open") == "true";
    if open && is(&names::SOFT) {
        let path = if is(&names::GATES) { "FENCE" } else { "OPEN" };
        return Some(shapes::Row { sturdy: 0, flags: 133, path, height: 0.0 });
    }
    if !is(&names::GATES) {
        return None;
    }
    let sturdy = match state.says("facing") {
        _ if open => 0,
        "north" | "south" => 3264,
        _ => 960,
    };
    Some(shapes::Row { sturdy, flags: 645, path: "FENCE", height: if open { 0.0 } else { 1.5 } })
}

/// Called by the mixin `true_shapes`.
pub fn correct_shapes(root: &Path) -> std::io::Result<()> {
    shapes::correct(root, DONE, right, |_| None)
}
