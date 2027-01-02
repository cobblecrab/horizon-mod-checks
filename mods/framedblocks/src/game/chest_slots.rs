// What hoppers and comparators find in a framed chest: `crate::game::machines::fnr_framedblocks_chest_slots`. The two halves of a double one
// are one, and none if something is in the way of a lid: `FramedChestBlockEntity.getChestItemHandler`.
use ::mod_framedblocks::chest;

use super::*;
use crate::game::api_values::TryIntoApi;

pub(super) fn view(containers: &Containers<'_>, pos: Pos, blocked_chests: bool) -> ::core::ops::ControlFlow<Option<View>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    static BOTH: ::std::sync::OnceLock<Arc<ModContainer>> = ::std::sync::OnceLock::new();
    let Some(BlockEntity::Mod(own)) = containers.world.block_entities.get(&pos) else { return Continue(()) };
    let state = |(x, y, z): Pos| containers.world.block(x, y, z).try_into_api().ok();
    let Some(there) = state(pos).filter(|there| chest::is_chest(*there)) else {
        return super::fnr_framedblocks_insides::view(containers, pos, own.id());
    };
    if own.id().is_empty() {
        return Break(None);
    }
    let blocked = |p: Pos| {
        let above = containers.world.block(p.0, p.1 + 1, p.2);
        containers.behaviours.facts(above).flags & ::horizon_world::level::data::state_flags::CONDUCTOR != 0 || cat_sitting_above(containers.mobs, p)
    };
    if blocked_chests && blocked(pos) {
        return Break(None);
    }
    let Some(([x, y, z], right)) = chest::partner([pos.0, pos.1, pos.2], there, |[x, y, z]| state((x, y, z))) else { return Continue(()) };
    let other = (x, y, z);
    if blocked_chests && blocked(other) {
        return Break(None);
    }
    let parts = if right { [pos, other] } else { [other, pos] }.map(|half| (half, 27)).to_vec();
    let container = Arc::clone(BOTH.get_or_init(|| Arc::new(chest::container(54))));
    Break(Some(View { parts, kind: Kind::Mod, container: Some(container) }))
}

/// How strong a comparator reads a framed chest or a secret storage: only the slots with something in them count, so one full stack is a full
/// chest. `ResourceHandlerUtil.getRedstoneSignalFromResourceHandler` of NeoForge.
pub(super) fn signal(containers: &Containers<'_>, view: &View) -> ::core::ops::ControlFlow<i32> {
    use ::core::ops::ControlFlow::{Break, Continue};
    if view.kind != Kind::Mod {
        return Continue(());
    }
    let (x, y, z) = view.parts[0].0;
    if !containers.world.block(x, y, z).try_into_api().is_ok_and(chest::holds) {
        return Continue(());
    }
    let (mut total, mut filled) = (0.0f32, 0);
    for stack in (0..view.len()).filter_map(|slot| containers.insertion_item(view, slot)).filter(|stack| stack.count > 0) {
        total += (stack.count as f32 / containers.max_stack(&stack) as f32).min(1.0);
        filled += 1;
    }
    Break(if filled == 0 { 0 } else { (total / filled as f32 * 14.0).floor() as i32 + i32::from(total > 0.0) })
}
