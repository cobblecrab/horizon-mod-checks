/// The tick of each pump, in the order in which all machines tick.
pub struct Pumps {
    own: OwnBlockEntities,
}

impl Default for Pumps {
    fn default() -> Self {
        Self { own: OwnBlockEntities::new(&["rangedpumps:pump"]) }
    }
}

impl BlockEntityTickSlot for Pumps {
    fn before(&mut self, tick: &mut BlockEntityTick<'_, '_>) -> LoopFlow {
        if self.own.contains(tick) {
            tick_pump(tick.game, tick.pos);
            return LoopFlow::Skip;
        }
        LoopFlow::Continue
    }
}

fn tick_pump(game: &mut Game<'_>, pos: Pos) {
    use ::mod_rangedpumps::{game as pumps, pump, settings};
    let settings = settings::get();
    let (now, lowest) = (game.world.game_time, game.world.shape.min_y);
    let at = [pos.0, pos.1, pos.2];
    let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get_mut(&pos) else { return };
    let entity = &mut ***entity;
    let next = pump::visit(&entity.nbt, &mut entity.data, &settings, now);
    match next {
        pump::Next::Skip => return,
        pump::Next::Sleep => return game.world.block_entities.sleep(pos),
        pump::Next::Tick | pump::Next::Look | pump::Next::Give => {}
    }
    let is_water = next == pump::Next::Give && pump::holds_water(&entity.nbt);
    let block = pump::next(&entity.nbt, &entity.data, at, &settings, lowest);
    let Some(level) = game.level(game.dim.id()) else { return };
    let around_air = |game: &Game<'_>| pumps::SIDES.map(|side| is_air(game, pumps::beside(at, side)));
    if next == pump::Next::Give {
        let air = around_air(game);
        if pumps::nobody_takes(game, level, at, air, is_water) {
            return;
        }
    }
    let changed = if next == pump::Next::Look && pumps::is_powered(game, level, at) {
        return;
    } else if next == pump::Next::Look && block.is_none_or(|block| holds_no_liquid(game, block)) {
        let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get_mut(&pos) else { return };
        let entity = &mut ***entity;
        pump::pass(&mut entity.nbt, &mut entity.data, at, &settings, lowest);
        true
    } else {
        let around = pumps::Around {
            elsewhere: block.is_some_and(|[x, _, z]| !game.streaming.may_hold((x >> 4, z >> 4))),
            air: around_air(game),
        };
        let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get_mut(&pos) else { return };
        // Out of the world meanwhile, as Horizon does it: what somebody put in it now would be lost.
        let mut taken = ::std::mem::take(&mut **entity);
        let fields = &mut *taken;
        let changed = pumps::tick(game, level, at, around, &mut fields.nbt, &mut fields.data);
        if let Some(BlockEntity::Mod(entity)) = game.world.block_entities.get_mut(&pos)
            && entity.id().is_empty()
        {
            **entity = taken;
        }
        changed
    };
    if changed {
        game.world.mark_dirty((pos.0 >> 4, pos.2 >> 4));
    }
}

/// Whether there is nothing to take, as far as this thread can see.
fn holds_no_liquid(game: &Game<'_>, [x, y, z]: [i32; 3]) -> bool {
    game.streaming.may_hold((x >> 4, z >> 4))
        && game.world.is_loaded_at(x, y, z)
        && game.res.behaviours().fluid(game.world.block(x, y, z)).kind == ::horizon_world::fluid::FluidKind::Empty
}

fn is_air(game: &Game<'_>, [x, y, z]: [i32; 3]) -> bool {
    game.streaming.may_hold((x >> 4, z >> 4)) && game.world.is_loaded_at(x, y, z) && game.world.block(x, y, z).0 == 0
}
