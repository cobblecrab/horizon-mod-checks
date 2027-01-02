// The powered saw's tick when nobody touched it since the last one: `crate::game::machines::fnr_framedblocks_saws`, for `loops/saws.rs`.
use ::horizon_core::nbt::Tag;
use ::mod_api::ServerHost;
use ::mod_framedblocks::powered_saw::{self, ENERGY, Next, PROGRESS};

use super::*;

fn place(game: &mut Game<'_>, pos: Pos) -> (&'static str, [i32; 3]) {
    let host: &mut dyn ServerHost = game;
    (host.dimension(), [pos.0, pos.1, pos.2])
}

/// Whether that was the whole tick.
pub(in crate::game) fn goes_on(game: &mut Game<'_>, pos: Pos) -> bool {
    let place = place(game, pos);
    let Some(BlockEntity::Mod(own)) = game.world.block_entities.get_mut(&pos) else { return false };
    let seen = (own.revision().identity(), own.revision().changes());
    match powered_saw::goes_on(place, seen, &own.data) {
        None => false,
        Some(Next::Nothing) => true,
        Some(Next::Works(progress, energy)) => {
            // Taken once, because each time counts as a change.
            let fields = &mut ***own;
            fields.data[PROGRESS] = progress;
            fields.data[ENERGY] = energy;
            fields.nbt.insert("energy".into(), Tag::Int(energy));
            game.world.mark_dirty((pos.0 >> 4, pos.2 >> 4));
            true
        }
    }
}

/// It had its whole tick.
pub(in crate::game) fn ticked(game: &mut Game<'_>, pos: Pos) {
    let place = place(game, pos);
    if let Some(BlockEntity::Mod(own)) = game.world.block_entities.get(&pos) {
        powered_saw::ticked(place, (own.revision().identity(), own.revision().changes()));
    }
}
