/// Lets every framed hopper do its work, which the game does only for its own: `FramedHopperBlock.getTicker`.
pub struct Hoppers {
    own: OwnBlockEntities,
}

impl Default for Hoppers {
    fn default() -> Self {
        Self { own: OwnBlockEntities::new(&["framedblocks:framed_hopper"]) }
    }
}

impl BlockEntityTickSlot for Hoppers {
    fn before(&mut self, tick: &mut BlockEntityTick<'_, '_>) -> LoopFlow {
        if !self.own.contains(tick) {
            return LoopFlow::Continue;
        }
        crate::game::machines::fnr_framedblocks_insides::tick(tick.game, tick.pos);
        LoopFlow::Skip
    }
}
