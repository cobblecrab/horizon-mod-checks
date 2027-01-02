//! Macaw's Paths and Pavings for Horizon.
//!
//! The blocks themselves are data, written by tools/macaw/generate.py. This is what data can't say: which way a path is laid, the
//! bricks you engrave with a pickaxe and the paths you flatten with a shovel, the grey line below some names, and what the low
//! shapes mean for light, redstone, mobs and what stands on them (`shapes`).
use mod_api::{
    BlockKey, BlockPart, BlockState, BlockUpdateFlags, ClientHost, Flow, Hand, Hooks, Host, HostBlockStates, HostSide, Identifier, InteractionResult,
    ItemStack, ItemTooltipEvent, LevelHost, LogicalSide, MirrorEvent, RandomSource, Registrar, RegistrationContext, RotateEvent, ServerHost,
    SoundSource, StateForPlacementEvent, UseItemOnBlockEvent, UseItemOnEvent, UsePhase, WorldgenHost,
};
use std::path::Path;
use std::sync::OnceLock;

mod facing;
#[cfg(test)]
mod files;
pub mod names;
mod shapes;
mod told;

const ID: &str = "mcwpaths";
/// The file that says the tables were corrected. Its number goes up when `right` changes.
const DONE: &str = "mcwpaths-shapes-1.txt";

/// What a tool does to a block, and undoes again.
struct Worked {
    property: &'static str,
    tools: &'static str,
    sound: &'static str,
}

const ENGRAVES: Worked = Worked { property: "engraved", tools: "minecraft:pickaxes", sound: "minecraft:ui.stonecutter.take_result" };
const FLATTENS: Worked = Worked { property: "flattened", tools: "minecraft:shovels", sound: "minecraft:item.shovel.flatten" };

impl Worked {
    fn by(&self, host: &dyn Host, stack: Option<&ItemStack>) -> bool {
        let tags = host.tags();
        let tool = Identifier::parse(self.tools).ok().and_then(|id| tags.key(&id));
        stack.zip(tool).and_then(|(stack, tool)| tags.is_in_tag(stack.item(), tool)) == Some(true)
    }
}

#[mod_api::horizon_part]
impl BlockPart for &'static Worked {
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        if !self.by(host, click.stack) {
            return Some(InteractionResult::Pass);
        }
        let player = host.player(click.player)?;
        let level = player.entity().level(host)?;
        let pitch = level.with_random(host, |random| random.next_float())? * 0.1 + 0.9;
        let middle = click.pos.map(|at| f64::from(at) + 0.5);
        level.play_sound(host, self.sound, middle, SoundSource::Blocks, 1.0, pitch);
        let states = host.block_states();
        let now = event.state.property(&states, self.property).ok().flatten() == Some("true");
        let next = event.state.with(&states, self.property, if now { "false" } else { "true" }).ok()?;
        let _ = level.set_block(host, click.pos, next, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        if player.is_creative(host) != Some(true) {
            let slot = if click.hand == Hand::Main { mod_api::EquipmentSlot::MainHand } else { mod_api::EquipmentSlot::OffHand };
            host.living(player.entity())?.hurt_and_break(host, slot, 1);
        }
        Some(InteractionResult::Success)
    }
}

/// A path with a direction.
struct Laid;

#[mod_api::horizon_part]
impl BlockPart for Laid {
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        facing::placed(level, event).map(Some)
    }
    fn rotate(&self, context: &dyn WorldgenHost, event: &mut RotateEvent<'_>) {
        facing::rotate(context, event);
    }

    fn mirror(&self, _: &dyn WorldgenHost, event: &mut MirrorEvent<'_>) {
        facing::mirror(event);
    }
}

#[derive(Default)]
pub struct Paths {
    /// The blocks a tool works on, and how.
    worked: OnceLock<Vec<(BlockKey, &'static Worked)>>,
}

#[mod_api::horizon_mod]
impl Hooks for Paths {
    /// Nothing changes here. Because the mod listens, Horizon lets the creative search look in what each item shows, as Java does.
    fn item_tooltip(&self, _: &dyn ClientHost, _: &mut ItemTooltipEvent<'_>) {}

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        told::register(registrar);
        for id in names::FACING {
            let block = registrar.block_key(id);
            registrar.block_part(block, Laid);
        }
        let engraved = names::ENGRAVED.iter().map(|id| (id, &ENGRAVES));
        let all = engraved.chain(names::FLATTENED.iter().map(|id| (id, &FLATTENS)));
        let all: Vec<_> = all.map(|(id, worked)| (registrar.block_key(id), worked)).collect();
        for &(block, worked) in &all {
            registrar.block_part(block, worked);
        }
        let _ = self.worked.set(all);
    }

    /// The player's own game knows at once that the tool did something: the arm swings, and the other hand doesn't put its torch
    /// down. The server does the rest.
    fn use_item_on_block(&self, host: HostSide, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        let click = event.click;
        let HostSide::Client(host) = host else { return Flow::Continue };
        if click.side != LogicalSide::Client || event.phase != UsePhase::Block || click.stack.is_none() {
            return Flow::Continue;
        }
        let level = host.player(click.player).and_then(|player| player.entity().level(host));
        let Some(state) = level.and_then(|level| level.block_state(host, click.pos)) else { return Flow::Continue };
        let block = state.block();
        let worked = self.worked.get().and_then(|all| all.iter().find(|(one, _)| *one == block));
        if worked.is_none_or(|(_, worked)| !worked.by(host, click.stack)) {
            return Flow::Continue;
        }
        *event.cancellation_result = InteractionResult::Success;
        event.cancelled = true;
        Flow::Cancel
    }
}

/// What the original answers for its low shapes. Every other block has the answers of what it is made like.
fn right(state: &shapes::State) -> Option<shapes::Row> {
    let block = state.block.as_str();
    let low = |flags| Some(shapes::Row { sturdy: 0, flags, path: "OPEN", height: 0.061875 });
    if block == "mcwpaths:pale_oak_planks_path" {
        // The only one without its own hardness, so the game doesn't count it as solid.
        return low(133);
    }
    if names::THIN.contains(&block) {
        return low(645);
    }
    let worked = |ids: &[&str], property| ids.contains(&block) && state.says(property) == "true";
    let lower = worked(&names::ENGRAVED, "engraved") || worked(&names::FLATTENED, "flattened");
    lower.then_some(shapes::Row { sturdy: 8001, flags: 645, path: "OPEN", height: 0.9375 })
}

/// Called by the mixin `true_shapes`.
pub fn correct_shapes(root: &Path) -> std::io::Result<()> {
    shapes::correct(root, DONE, right, |_| None)
}
