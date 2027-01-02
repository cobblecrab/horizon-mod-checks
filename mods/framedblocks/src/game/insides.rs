// The framed bookshelf, shelf and hopper in the game's own rules: `crate::game::machines::fnr_framedblocks_insides`. What a hopper finds in
// them, and what a framed hopper does itself, is what the game does with its own.
use ::core::ops::ControlFlow::{self, Break, Continue};
use ::horizon_core::nbt::Tag;
use ::mod_framedblocks::insides::{self, Inside};

use super::*;
use crate::game::api_values::TryIntoApi;

/// Where a hopper keeps how long it waits before it moves the next thing.
const WAITS: &str = "TransferCooldown";

fn of(world: &World, pos: Pos) -> Option<(Inside, usize)> {
    insides::of(world.block(pos.0, pos.1, pos.2).try_into_api().ok()?)
}

/// `Containers::view` for one of the three.
pub(super) fn view(containers: &Containers<'_>, pos: Pos, own: &str) -> ControlFlow<Option<View>> {
    let Some((inside, slots)) = of(containers.world, pos) else { return Continue(()) };
    if own.is_empty() {
        return Break(None);
    }
    let kind = match inside {
        Inside::Books => Kind::Bookshelf,
        Inside::Shelf => Kind::Generic,
        Inside::Hopper => Kind::Hopper,
    };
    Break(Some(View { parts: vec![(pos, slots)], kind, container: None }))
}

/// `Game::forget_gone_hoppers`, which only knows the game's own hoppers.
pub(in crate::game) fn forget(game: &mut Game<'_>) -> ControlFlow<()> {
    let world = &game.world;
    game.hoppers.retain(|pos, _| match world.block_entities.get(pos) {
        Some(BlockEntity::Chest(items)) => items.len() == HOPPER_SLOTS,
        Some(BlockEntity::Mod(_)) => of(world, *pos).is_some_and(|(inside, _)| inside == Inside::Hopper),
        _ => false,
    });
    Break(())
}

fn is_hopper(world: &World, pos: Pos) -> bool {
    of(world, pos).is_some_and(|(inside, _)| inside == Inside::Hopper)
}

/// `HopperBlockEntity.pushItemsTick` for a framed hopper. It's `Game::tick_hopper`, which itself gives up on a block that isn't the game's
/// own hopper. One with nothing to do sleeps as the game's own does, by the same rules: all that wakes those goes by their place.
pub(in crate::game) fn tick(game: &mut Game<'_>, pos: Pos) {
    let time = game.world.game_time;
    let kept = game.world.block_entities.stored(pos);
    if !game.hoppers.contains_key(&kept) {
        locked_by_item(game, kept);
    }
    let world = &game.world;
    let state = game.hoppers.entry(kept).or_insert_with(|| HopperState::with_cooldown(waits(world, &kept)));
    state.cooldown = state.cooldown.wrapping_sub(1);
    state.ticked = time;
    if state.cooldown > 0 {
        return;
    }
    state.cooldown = 0;
    let state = game.world.block(pos.0, pos.1, pos.2);
    game.hopper_try_move_items_with_state(pos, state);
    // Not before `write_down` saved that it waits for nothing: it leaves out what sleeps.
    if waits(&game.world, &kept) == 0 {
        game.sleep_idle_hopper(pos, state);
    }
}

/// `BaseContainerBlockEntity.applyImplicitComponents`: a hopper put down from an item with a lock is locked. Horizon does that for its own
/// containers and leaves the lock of a mod's among the components that nobody read. Asked once, at a hopper's first tick.
fn locked_by_item(game: &mut Game<'_>, pos: Pos) {
    let Some(Tag::Compound(source)) = game.world.block_entity_source(pos) else { return };
    let Some(Tag::Compound(components)) = source.get(&"components".into()) else { return };
    let Some(lock) = components.get(&"minecraft:lock".into()) else { return };
    let mut left = components.clone();
    left.remove(&"minecraft:lock".into());
    let now = [("lock".into(), lock.clone()), ("components".into(), Tag::Compound(left))];
    game.world.set_block_entity_metadata(pos, &Tag::Compound(now.into_iter().collect()));
}

/// How long the framed hopper at `pos` still waits, as it was saved.
fn waits(world: &World, pos: &Pos) -> i32 {
    let Some(BlockEntity::Mod(own)) = world.block_entities.get(pos) else { return -1 };
    if let Some(Tag::Int(waits)) = own.nbt.get(&WAITS.into()) { *waits } else { -1 }
}

/// `HopperBlockEntity.saveAdditional`: how long each framed hopper waits, once all of them had their turn. The game does it for its own as
/// a world is saved.
pub(in crate::game) fn write_down(game: &mut Game<'_>) {
    for (pos, state) in &game.hoppers {
        if !game.world.block_entities.is_asleep(pos)
            && is_hopper(&game.world, *pos)
            && waits(&game.world, pos) != state.cooldown
            && let Some(BlockEntity::Mod(own)) = game.world.block_entities.get_mut(pos)
        {
            own.nbt.insert(WAITS.into(), Tag::Int(state.cooldown));
        }
    }
}

/// `HopperBlock.entityInside` for the items that fall into a framed hopper, as `Game::hoppers_catch_items` does it for the game's own.
pub(in crate::game) fn catch_items(game: &mut Game<'_>, ticked: &FxHashMap<u32, Option<Vec3>>) {
    if game.dropped.is_empty() || game.hoppers.is_empty() {
        return;
    }
    let ours: Vec<Pos> = game
        .hoppers
        .keys()
        .copied()
        .filter(|pos| matches!(game.world.block_entities.get(pos), Some(BlockEntity::Mod(_))) && is_hopper(&game.world, *pos))
        .collect();
    for pos in ours {
        let at = Vec3::from_block(BlockPos::new(pos.0, pos.1, pos.2));
        let mouth = Aabb::new(Vec3::new(0.0, 11.0 / 16.0, 0.0), Vec3::new(1.0, 2.0, 1.0)).move_by(at);
        let block = Aabb::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)).move_by(at);
        let mut i = 0;
        while i < game.dropped.len() {
            let item = &game.dropped[i];
            let moves = item.position != item.previous || ticked.contains_key(&item.id);
            let bounds = item.bounds();
            let was = bounds.move_by(item.previous.subtract(item.position));
            let inside = bounds.intersects(block) || was.intersects(block);
            if item.stack.count == 0 || !moves || !inside || !bounds.intersects(mouth) || !game.hopper_take_item(pos, i) {
                i += 1;
            }
        }
    }
}

/// A hopper of the game beside or under ours stays awake, as beside one of its own: ours reads when it last ticked.
pub(in crate::game) fn awake(game: &Game<'_>, pos: Pos) -> ControlFlow<()> {
    let beside = [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)];
    if beside.iter().any(|(x, y, z)| is_hopper(&game.world, (pos.0 + x, pos.1 + y, pos.2 + z))) { Break(()) } else { Continue(()) }
}

/// What is in a container changed: `ChiseledBookShelfBlockEntity.setItem`, `ShelfBlockEntity.setChanged`.
pub(in crate::game) fn changed(game: &mut Game<'_>, pos: Pos) {
    if !matches!(game.world.block_entities.get(&pos), Some(BlockEntity::Mod(_))) {
        return;
    }
    match of(&game.world, pos) {
        Some((Inside::Books, _)) => {
            if let Some(level) = game.native_level_here() {
                ::mod_framedblocks::insides::changed(game, level, [pos.0, pos.1, pos.2]);
            }
        }
        Some((Inside::Shelf, _)) => game.mark_block_entity_updated(pos),
        _ => {}
    }
}

/// `ShelfBlockEntity.setChanged`, as a hopper calls it.
pub(in crate::game) fn activated(game: &mut Game<'_>, pos: Pos) {
    if matches!(game.world.block_entities.get(&pos), Some(BlockEntity::Mod(_)))
        && of(&game.world, pos).is_some_and(|(inside, _)| inside == Inside::Shelf)
    {
        let state = game.world.block(pos.0, pos.1, pos.2);
        game.post_block_game_event("minecraft:block_activate", [pos.0, pos.1, pos.2], None, Some(state));
    }
}
