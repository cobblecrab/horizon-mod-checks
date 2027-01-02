/// The powered saw's tick when nobody touched it since the last one, on the block entity itself: `powered_saw::goes_on` says why.
pub struct Saws {
    own: OwnBlockEntities,
}

impl Default for Saws {
    fn default() -> Self {
        Self { own: OwnBlockEntities::new(&["framedblocks:powered_framing_saw"]) }
    }
}

impl BlockEntityTickSlot for Saws {
    fn before(&mut self, tick: &mut BlockEntityTick<'_, '_>) -> LoopFlow {
        if self.own.contains(tick) && crate::game::machines::fnr_framedblocks_saws::goes_on(tick.game, tick.pos) {
            LoopFlow::Skip
        } else {
            LoopFlow::Continue
        }
    }

    fn after(&mut self, tick: &mut BlockEntityTick<'_, '_>) {
        if self.own.contains(tick) {
            crate::game::machines::fnr_framedblocks_saws::ticked(tick.game, tick.pos);
        }
    }
}
