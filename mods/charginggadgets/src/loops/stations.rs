use ::mod_charginggadgets::rules::Easy;

/// A station that has nothing to do sleeps until something changes it: more power, a click, a hopper. One that only goes on
/// burning, or only gets power, has its tick here, because Horizon copies all of a mod's block for a tick of the mod's own.
pub struct Stations {
    own: OwnBlockEntities,
}

impl Default for Stations {
    fn default() -> Self {
        Self { own: OwnBlockEntities::new(&[::mod_charginggadgets::KIND]) }
    }
}

impl BlockEntityTickSlot for Stations {
    fn before(&mut self, tick: &mut BlockEntityTick<'_, '_>) -> LoopFlow {
        if !self.own.contains(tick) {
            return LoopFlow::Continue;
        }
        match easy(tick.game, tick.pos) {
            Some(Easy::Burns) => tick.game.world.mark_dirty((tick.pos.0 >> 4, tick.pos.2 >> 4)),
            Some(Easy::Rests) => tick.game.world.block_entities.sleep(tick.pos),
            None => return LoopFlow::Continue,
        }
        LoopFlow::Skip
    }

    fn after(&mut self, tick: &mut BlockEntityTick<'_, '_>) {
        let (x, y, z) = tick.pos;
        if tick.kind == TickedKind::Mod && ::mod_charginggadgets::may_sleep([x, y, z]) {
            tick.game.world.block_entities.sleep(tick.pos);
        }
    }
}

fn easy(game: &mut Game<'_>, pos: Pos) -> Option<Easy> {
    let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get_mut(&pos) else { return None };
    let entity = &mut ***entity;
    if entity.items.get(::mod_charginggadgets::rules::CHARGE).is_some_and(Option::is_some) {
        return None;
    }
    let empty = entity.items.iter().all(Option::is_none);
    ::mod_charginggadgets::rules::easy(&mut entity.nbt, &mut entity.data, empty)
}
