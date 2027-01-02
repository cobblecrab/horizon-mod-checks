//! Macaw's Doors for Horizon.
//!
//! The doors themselves are data, written by tools/macaw/generate.py: most do nothing that Minecraft's own doors don't. This is
//! what data can't say: the garage doors, the sound of the sliding and the stable doors, the grey line below the names of the
//! prints, and what the thin shapes mean for light, redstone, mobs and what hangs on them (`shapes`).
use mod_api::{
    BlockKey, ClientHost, Flow, Hooks, HostSide, InteractionResult, ItemKey, ItemTooltipEvent, LogicalSide,
    Registrar, RegistrationContext, RenderTooltipGatherComponentsEvent, UseItemOnBlockEvent, UsePhase,
};
use std::path::Path;
use std::sync::OnceLock;

mod facing;
mod garage;
pub mod long_lines;
#[cfg(test)]
mod files;
pub mod names;
mod shapes;
mod told;

const ID: &str = "mcwdoors";
/// The file that says the tables were corrected. Its number goes up when `right` changes.
const DONE: &str = "mcwdoors-shapes-1.txt";

#[derive(Default)]
pub struct Doors {
    garage: OnceLock<Vec<(BlockKey, ItemKey)>>,
}

#[mod_api::horizon_mod]
impl Hooks for Doors {
    /// Nothing changes here. Because the mod listens, Horizon lets the creative search look in what each item shows, as Java does.
    fn item_tooltip(&self, _: &dyn ClientHost, _: &mut ItemTooltipEvent<'_>) {}

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        told::register(registrar);
        let garage: Vec<_> = names::GARAGE.iter().map(|id| (registrar.block_key(id), registrar.item_key(id))).collect();
        for &(block, item) in &garage {
            registrar.block_part(block, garage::Garage { block, item, known: Default::default() });
        }
        let _ = self.garage.set(garage);
    }

    fn render_tooltip_gather_components(&self, host: &dyn ClientHost, event: &mut RenderTooltipGatherComponentsEvent<'_>) -> Flow {
        if self.garage.get().is_some_and(|all| all.iter().any(|(_, item)| *item == event.stack.item())) {
            long_lines::break_up(host, event);
        }
        Flow::Continue
    }

    /// The player's own game knows at once that a garage door was used: the arm swings, and nothing in the hand is put down. The
    /// server does the rest.
    fn use_item_on_block(&self, host: HostSide, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        let click = event.click;
        let HostSide::Client(host) = host else { return Flow::Continue };
        if click.side != LogicalSide::Client || event.phase != UsePhase::Block {
            return Flow::Continue;
        }
        let level = host.player(click.player).and_then(|player| player.entity().level(host));
        let Some(state) = level.and_then(|level| level.block_state(host, click.pos)) else { return Flow::Continue };
        let door = self.garage.get().and_then(|all| all.iter().find(|(block, _)| *block == state.block()));
        if door.is_none_or(|(_, item)| click.stack.is_some_and(|stack| stack.item() == *item)) {
            return Flow::Continue;
        }
        *event.cancellation_result = InteractionResult::Success;
        event.cancelled = true;
        Flow::Cancel
    }
}

/// What the original answers for its thin doors. Every other door has the answers of what it is made like.
fn right(state: &shapes::State) -> Option<shapes::Row> {
    let block = state.block.as_str();
    let is = |ids: &[&str]| ids.contains(&block);
    let (shoji, stable) = (is(&names::SHOJI), is(&names::STABLE));
    if is(&names::GARAGE) {
        let sturdy = if matches!(state.says("facing"), "north" | "south") { 960 } else { 3264 };
        return Some(shapes::Row { sturdy, flags: 640, path: "BLOCKED", height: 1.0 });
    }
    if !shoji && !stable {
        return None;
    }
    if state.says("open") == "true" {
        // Nothing is in the way of an open one.
        return Some(shapes::Row { sturdy: 0, flags: 133, path: "DOOR_OPEN", height: 0.0 });
    }
    let (sturdy, height) = match state.says("facing") {
        "north" | "south" if shoji => (3264, 1.0),
        _ if shoji => (960, 1.0),
        "west" => (2048, 0.99875),
        "south" => (256, 0.99875),
        _ => (0, 0.99875),
    };
    let path = if block == "mcwdoors:jail_door" { "DOOR_IRON_CLOSED" } else { "DOOR_WOOD_CLOSED" };
    Some(shapes::Row { sturdy, flags: 640, path, height })
}

/// The sliding and the stable doors have a sound of their own, whoever or whatever opens them. The rest of what a door does is
/// Minecraft's, with the same loudness and pitch.
fn sound(block: &str) -> Option<&'static str> {
    (names::SHOJI.contains(&block) || names::STABLE.contains(&block)).then_some("mcwdoors:block.shoji")
}

/// Called by the mixin `true_shapes`.
pub fn correct_shapes(root: &Path) -> std::io::Result<()> {
    shapes::correct(root, DONE, right, sound)
}
